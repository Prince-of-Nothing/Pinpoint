//! Per-domain reload (audit M2).
//!
//! The data is grouped into domains, and each domain is a set of tables that are reloaded
//! together. Migration 25 puts a trigger on each of those tables. The trigger bumps the
//! domain's version in `pinpoint_domain_versions` inside the writer's own transaction, so a
//! write and its version bump commit together. A refresh reads the versions first and reloads
//! only the domains whose version moved since this replica last loaded them. Before this, every
//! `/api/` request read every table.

use std::collections::HashMap;

use super::store::Store;

/// One reloadable group of tables. The names match `pinpoint_domain_versions.domain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Domain {
    /// `pinpoint_users`.
    Users,
    /// `pinpoint_friendships`.
    Friendships,
    /// `pinpoint_shares`, `pinpoint_locations`, `pinpoint_checkins` and `pinpoint_emergencies`.
    Locations,
    /// `pinpoint_diagnostic_reports` and `pinpoint_admin_audit`.
    Diagnostics,
    /// `pinpoint_messages` and `pinpoint_message_keys`.
    Messages,
}

impl Domain {
    pub(crate) const ALL: [Domain; 5] = [
        Domain::Users,
        Domain::Friendships,
        Domain::Locations,
        Domain::Diagnostics,
        Domain::Messages,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Domain::Users => "users",
            Domain::Friendships => "friendships",
            Domain::Locations => "locations",
            Domain::Diagnostics => "diagnostics",
            Domain::Messages => "messages",
        }
    }
}

/// The domains this service loads whose version differs from the one it last loaded. A domain
/// with no remembered version counts as changed, so the first load reads everything.
pub(crate) fn changed_domains(
    versions: &HashMap<String, i64>,
    seen: &HashMap<&'static str, i64>,
    loaded: impl Fn(Domain) -> bool,
) -> Vec<Domain> {
    Domain::ALL
        .into_iter()
        .filter(|domain| loaded(*domain))
        .filter(|domain| versions.get(domain.name()) != seen.get(domain.name()))
        .collect()
}

/// The current version of every domain. An empty map means the versions are unknown: the table
/// is missing (migration 25 is not applied yet), the role cannot read it, or the read failed.
/// The caller then reloads every domain and remembers none of them.
pub(crate) async fn read_domain_versions(pool: &sqlx::PgPool) -> HashMap<String, i64> {
    match sqlx::query_as::<_, (String, i64)>("SELECT domain, version FROM pinpoint_domain_versions")
        .fetch_all(pool)
        .await
    {
        Ok(rows) => rows.into_iter().collect(),
        Err(error) => {
            tracing::warn!(%error, "domain versions unreadable; reloading every domain");
            HashMap::new()
        }
    }
}

/// Moves the fields of `domains` from one store to another, leaving the source's fields empty.
/// Counters are not moved; see [`Store::raise_counters`].
pub(crate) fn move_domains(from: &mut Store, to: &mut Store, domains: &[Domain]) {
    for domain in domains {
        match domain {
            Domain::Users => to.users = std::mem::take(&mut from.users),
            Domain::Friendships => to.friendships = std::mem::take(&mut from.friendships),
            Domain::Locations => {
                to.shares = std::mem::take(&mut from.shares);
                to.locations = std::mem::take(&mut from.locations);
                to.check_ins = std::mem::take(&mut from.check_ins);
                to.emergencies = std::mem::take(&mut from.emergencies);
            }
            Domain::Diagnostics => {
                to.diagnostic_reports = std::mem::take(&mut from.diagnostic_reports);
                to.admin_audit = std::mem::take(&mut from.admin_audit);
            }
            Domain::Messages => {
                to.messages = std::mem::take(&mut from.messages);
                to.message_keys = std::mem::take(&mut from.message_keys);
            }
        }
    }
}

impl Store {
    /// Raises this store's id counters for `domains` to at least the loaded store's values. A
    /// counter never moves down: an id handed out here but not yet saved must not be reused.
    pub(crate) fn raise_counters(&mut self, loaded: &Store, domains: &[Domain]) {
        for domain in domains {
            match domain {
                Domain::Users => {
                    self.next_user_id = self.next_user_id.max(loaded.next_user_id);
                }
                Domain::Friendships => {
                    self.next_friendship_id =
                        self.next_friendship_id.max(loaded.next_friendship_id);
                }
                Domain::Locations => {
                    self.next_share_id = self.next_share_id.max(loaded.next_share_id);
                    self.next_check_in_id = self.next_check_in_id.max(loaded.next_check_in_id);
                    self.next_emergency_id = self.next_emergency_id.max(loaded.next_emergency_id);
                }
                Domain::Diagnostics => {
                    self.next_report_id = self.next_report_id.max(loaded.next_report_id);
                    self.next_audit_id = self.next_audit_id.max(loaded.next_audit_id);
                }
                Domain::Messages => {
                    self.next_message_id = self.next_message_id.max(loaded.next_message_id);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(pairs: &[(&str, i64)]) -> HashMap<String, i64> {
        pairs
            .iter()
            .map(|(name, v)| (name.to_string(), *v))
            .collect()
    }

    fn seen(pairs: &[(&'static str, i64)]) -> HashMap<&'static str, i64> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn only_domains_whose_version_moved_reload() {
        let current = versions(&[
            ("users", 3),
            ("friendships", 0),
            ("locations", 5),
            ("diagnostics", 0),
            ("messages", 2),
        ]);
        let remembered = seen(&[
            ("users", 3),
            ("friendships", 0),
            ("locations", 4),
            ("diagnostics", 0),
            ("messages", 2),
        ]);
        let changed = changed_domains(&current, &remembered, |_| true);
        assert_eq!(changed, vec![Domain::Locations]);
    }

    #[test]
    fn a_domain_never_loaded_counts_as_changed() {
        let current = versions(&[("users", 1), ("friendships", 1)]);
        let changed = changed_domains(&current, &HashMap::new(), |_| true);
        assert_eq!(changed, vec![Domain::Users, Domain::Friendships]);
    }

    #[test]
    fn a_domain_this_service_does_not_load_is_never_reloaded() {
        let current = versions(&[("users", 1), ("messages", 9)]);
        let changed = changed_domains(&current, &HashMap::new(), |domain| {
            domain != Domain::Messages
        });
        assert_eq!(changed, vec![Domain::Users]);
    }

    #[test]
    fn moving_a_domain_leaves_the_others_in_place() {
        let mut current = Store::default();
        current.message_keys.insert(7, "kept by users".to_string());
        let mut incoming = Store::default();
        incoming.message_keys.insert(8, "fresh".to_string());
        let mut taken = Store::default();

        // Taking Messages out of the current store empties its keys there.
        move_domains(&mut current, &mut taken, &[Domain::Messages]);
        assert!(current.message_keys.is_empty());
        assert_eq!(
            taken.message_keys.get(&7).map(String::as_str),
            Some("kept by users")
        );

        // Installing a fresh Messages domain touches no other field.
        move_domains(&mut incoming, &mut current, &[Domain::Messages]);
        assert_eq!(
            current.message_keys.get(&8).map(String::as_str),
            Some("fresh")
        );
        assert!(current.users.is_empty());
        assert!(incoming.message_keys.is_empty());
    }

    #[test]
    fn a_counter_never_moves_down() {
        let mut current = Store::default();
        current.next_user_id = 10;
        current.next_message_id = 3;
        let mut loaded = Store::default();
        loaded.next_user_id = 4;
        loaded.next_message_id = 12;

        // Users is raised only to the larger value; Messages is not in the list, so it stays.
        current.raise_counters(&loaded, &[Domain::Users]);
        assert_eq!(current.next_user_id, 10);
        assert_eq!(current.next_message_id, 3);

        loaded.next_user_id = 15;
        current.raise_counters(&loaded, &[Domain::Users]);
        assert_eq!(current.next_user_id, 15);
    }
}
