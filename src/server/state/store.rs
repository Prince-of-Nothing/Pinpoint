//! Store: the shared in-memory aggregate (demo/local; Postgres-backed in prod).
//!
//! Split into per-domain sub-stores (`users`, `friendships`, `locations`)
//! so each service's data lives with its owner. `Store` is the facade the
//! handlers lock; domain modules (`users.rs`, `friendships.rs`,
//! `locations.rs`) hold the per-table load/persist logic. Serde shape is
//! unchanged (flat `users`/`friendships`/… keys) so the JSONB rollback
//! snapshot in `pinpoint_state` stays compatible.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::models::{
    AdminAuditEntry, CheckIn, DiagnosticReport, EmergencyAlert, FriendLocation, Friendship,
    LocationPoint, LocationShare, Message, PlaceNote, User,
};

/// Per-domain slices of the shared aggregate. `Store` keeps them as
/// separate fields (not one blob) so handlers and persistence already
/// work domain-by-domain; `mod.rs` orchestrates across them.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub users: Vec<User>,
    #[serde(default)]
    pub friendships: Vec<Friendship>,
    #[serde(default)]
    pub shares: Vec<LocationShare>,
    #[serde(default)]
    pub locations: Vec<FriendLocation>,
    #[serde(default)]
    pub check_ins: Vec<CheckIn>,
    #[serde(default)]
    pub emergencies: Vec<EmergencyAlert>,
    #[serde(default)]
    pub diagnostic_reports: Vec<DiagnosticReport>,
    #[serde(default)]
    pub admin_audit: Vec<AdminAuditEntry>,
    /// Private daily trail and place notes: never part of the shared JSON
    /// snapshot (photos can be large); loaded from their own tables and
    /// written directly.
    #[serde(skip)]
    pub location_history: Vec<LocationPoint>,
    #[serde(skip)]
    pub place_notes: Vec<PlaceNote>,
    /// Routes being shown to friends, by owner. Used only without Postgres.
    #[serde(skip)]
    pub routes: std::collections::HashMap<i64, super::routes::StoredRoute>,
    /// E2E message public bundles by user id (JSON). Opaque to the server.
    #[serde(skip)]
    pub message_keys: std::collections::HashMap<i64, String>,
    /// E2E message envelopes. Never part of the shared JSON snapshot.
    #[serde(skip)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub next_user_id: i64,
    #[serde(default)]
    pub next_friendship_id: i64,
    #[serde(default)]
    pub next_share_id: i64,
    #[serde(default)]
    pub next_check_in_id: i64,
    #[serde(default)]
    pub next_emergency_id: i64,
    #[serde(default)]
    pub next_report_id: i64,
    #[serde(default)]
    pub next_audit_id: i64,
    #[serde(skip)]
    pub next_history_id: i64,
    #[serde(skip)]
    pub next_note_id: i64,
    #[serde(skip)]
    pub next_message_id: i64,
}

impl Store {
    pub fn new() -> Self {
        Self {
            next_user_id: 1,
            next_friendship_id: 1,
            next_share_id: 1,
            next_check_in_id: 1,
            next_emergency_id: 1,
            next_report_id: 1,
            next_audit_id: 1,
            next_history_id: 1,
            next_note_id: 1,
            next_message_id: 1,
            ..Default::default()
        }
    }

    /// Owned-field copy for the persist tick (lock released before I/O).
    pub(super) fn snapshot(&self) -> Self {
        Self {
            users: self.users.clone(),
            friendships: self.friendships.clone(),
            shares: self.shares.clone(),
            locations: self.locations.clone(),
            check_ins: self.check_ins.clone(),
            emergencies: self.emergencies.clone(),
            diagnostic_reports: self.diagnostic_reports.clone(),
            admin_audit: self.admin_audit.clone(),
            next_user_id: self.next_user_id,
            next_friendship_id: self.next_friendship_id,
            next_share_id: self.next_share_id,
            next_check_in_id: self.next_check_in_id,
            next_emergency_id: self.next_emergency_id,
            next_report_id: self.next_report_id,
            next_audit_id: self.next_audit_id,
            ..Default::default()
        }
    }

    pub fn find_user_by_email(&self, email: &str) -> Option<&User> {
        let email = email.trim();
        self.users
            .iter()
            .find(|u| u.email.trim().eq_ignore_ascii_case(email))
    }

    /// OAuth account lookup by `"provider:subject"` (never by email alone:
    /// that would let a provider identity take over a password account).
    pub fn find_user_by_identity(&self, subject: &str) -> Option<&User> {
        self.users
            .iter()
            .find(|u| u.identity_subject.as_deref() == Some(subject))
    }

    pub fn find_user_by_id(&self, id: i64) -> Option<&User> {
        self.users.iter().find(|u| u.id == id)
    }

    /// Removes accounts and every in-memory row that belongs to them. This is the
    /// one definition of what an account owns: add a per-user collection to
    /// [`Store`] and it is erased here, for the admin console, self-service
    /// deletion and the persist-time tombstone filter alike.
    ///
    /// It covers the same rows `AppState::sql_delete_user` removes from Postgres:
    /// friendships, every share attached to them (including a friend's share *to*
    /// the erased account), locations, check-ins, emergencies, the private trail
    /// and notes, message keys and envelopes, the account's diagnostic reports and
    /// the audit rows it authored.
    pub(crate) fn erase_users(&mut self, ids: &HashSet<i64>) {
        if ids.is_empty() {
            return;
        }
        let erased_friendships: HashSet<i64> = self
            .friendships
            .iter()
            .filter(|f| ids.contains(&f.requester_id) || ids.contains(&f.receiver_id))
            .map(|f| f.id)
            .collect();
        self.users.retain(|u| !ids.contains(&u.id));
        self.friendships
            .retain(|f| !ids.contains(&f.requester_id) && !ids.contains(&f.receiver_id));
        self.shares.retain(|s| {
            !ids.contains(&s.owner_id) && !erased_friendships.contains(&s.friendship_id)
        });
        self.locations.retain(|l| !ids.contains(&l.user_id));
        self.check_ins.retain(|c| !ids.contains(&c.user_id));
        self.emergencies.retain(|e| !ids.contains(&e.user_id));
        self.location_history.retain(|p| !ids.contains(&p.user_id));
        self.place_notes.retain(|n| !ids.contains(&n.user_id));
        self.routes.retain(|id, _| !ids.contains(id));
        self.message_keys.retain(|id, _| !ids.contains(id));
        self.messages
            .retain(|m| !ids.contains(&m.sender_id) && !ids.contains(&m.recipient_id));
        self.diagnostic_reports
            .retain(|r| r.user_id.is_none_or(|id| !ids.contains(&id)));
        self.admin_audit.retain(|a| !ids.contains(&a.actor_id));
    }

    /// Drop every share whose friendship is no longer in the store, and return how many.
    ///
    /// Unfriending removes the friendship and its shares in memory. With Postgres the share
    /// rows used to stay behind, and the next reload brought them back as shares the owner
    /// still saw. Reloading calls this, so an orphaned share is never served, whichever
    /// role wrote the row.
    pub(crate) fn drop_orphaned_shares(&mut self) -> usize {
        let live: HashSet<i64> = self.friendships.iter().map(|f| f.id).collect();
        let before = self.shares.len();
        self.shares.retain(|s| live.contains(&s.friendship_id));
        before - self.shares.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: i64) -> User {
        User {
            id,
            username: String::new(),
            account_nonce: String::new(),
            email: format!("user{id}@example.invalid"),
            full_name: format!("User {id}"),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".into(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
            admin_reset_pending: false,
        }
    }

    /// One row of every per-user collection for `user_id`, ids derived from it.
    fn add_rows_for(store: &mut Store, user_id: i64) {
        let id = user_id * 100;
        store.users.push(user(user_id));
        store.locations.push(FriendLocation {
            user_id,
            user_name: format!("User {user_id}"),
            latitude: 0.0,
            longitude: 0.0,
            precision_level: "exact".into(),
            updated_at: "now".into(),
            accuracy: None,
        });
        store.check_ins.push(CheckIn {
            id,
            user_id,
            user_name: format!("User {user_id}"),
            latitude: 0.0,
            longitude: 0.0,
            note: String::new(),
            kind: "manual".into(),
            created_at: "now".into(),
        });
        store.emergencies.push(EmergencyAlert {
            id,
            user_id,
            user_name: format!("User {user_id}"),
            latitude: 0.0,
            longitude: 0.0,
            created_at: "now".into(),
            resolved: false,
        });
        store.location_history.push(LocationPoint {
            id,
            user_id,
            latitude: 0.0,
            longitude: 0.0,
            accuracy: None,
            recorded_at: "now".into(),
        });
        store.place_notes.push(PlaceNote {
            id,
            user_id,
            latitude: 0.0,
            longitude: 0.0,
            label: "Home".into(),
            message: "private".into(),
            photo: None,
            created_at: "now".into(),
        });
        store.message_keys.insert(user_id, "{}".into());
        store.routes.insert(
            user_id,
            super::super::routes::StoredRoute {
                route: crate::models::SharedRoute {
                    user_id,
                    destination_name: "Home".into(),
                    destination_lat: 0.0,
                    destination_lon: 0.0,
                    path: Vec::new(),
                    eta: "now".into(),
                },
                expires_at: "now".into(),
            },
        );
        store.diagnostic_reports.push(DiagnosticReport {
            id,
            user_id: Some(user_id),
            username: Some(format!("user{user_id}")),
            category: "other".into(),
            message: "report".into(),
            app_version: "1.0.0".into(),
            platform: "web".into(),
            status: "open".into(),
            created_at: "now".into(),
        });
        store.admin_audit.push(AdminAuditEntry {
            id,
            actor_id: user_id,
            actor_username: format!("user{user_id}"),
            action: "user.update".into(),
            target: "user:9".into(),
            detail: None,
            created_at: "now".into(),
        });
    }

    fn friendship(id: i64, requester_id: i64, receiver_id: i64) -> Friendship {
        Friendship {
            id,
            requester_id,
            receiver_id,
            requester_name: format!("User {requester_id}"),
            receiver_name: format!("User {receiver_id}"),
            status: "accepted".into(),
            created_at: None,
            responded_at: None,
        }
    }

    fn share(id: i64, friendship_id: i64, owner_id: i64) -> LocationShare {
        LocationShare {
            id,
            friendship_id,
            owner_id,
            direction: "to_friend".into(),
            precision_level: "exact".into(),
            is_active: true,
            last_location_update_at: None,
            expires_at: None,
            label: None,
            share_route: false,
        }
    }

    #[test]
    fn a_share_whose_friendship_is_gone_is_dropped_and_the_rest_are_kept() {
        let mut store = Store::new();
        store.friendships = vec![friendship(1, 2, 3)];
        store.shares = vec![share(10, 1, 2), share(11, 9, 2), share(12, 1, 3)];
        assert_eq!(store.drop_orphaned_shares(), 1);
        let kept: Vec<i64> = store.shares.iter().map(|s| s.id).collect();
        assert_eq!(kept, vec![10, 12]);
    }

    #[test]
    fn with_no_friendships_every_share_is_an_orphan() {
        let mut store = Store::new();
        store.shares = vec![share(10, 1, 2)];
        assert_eq!(store.drop_orphaned_shares(), 1);
        assert!(store.shares.is_empty());
        assert_eq!(store.drop_orphaned_shares(), 0);
    }

    fn message(id: i64, sender_id: i64, recipient_id: i64) -> Message {
        Message {
            id,
            sender_id,
            recipient_id,
            ephemeral_public_key: String::new(),
            salt_to: String::new(),
            nonce_to: String::new(),
            ciphertext_to: String::new(),
            salt_from: String::new(),
            nonce_from: String::new(),
            ciphertext_from: String::new(),
            signature: String::new(),
            created_at: "now".into(),
            read_at: None,
        }
    }

    /// Friends 1 and 2, an unrelated pair 3 and 4, a share each way between 1 and 2, and
    /// messages inside both pairs.
    fn populated() -> Store {
        let mut store = Store::new();
        for user_id in 1..=4 {
            add_rows_for(&mut store, user_id);
        }
        store.friendships = vec![friendship(12, 1, 2), friendship(34, 3, 4)];
        store.shares = vec![share(121, 12, 1), share(122, 12, 2), share(341, 34, 3)];
        store.messages = vec![message(1, 1, 2), message(2, 2, 1), message(3, 3, 4)];
        store
    }

    fn user_ids(store: &Store) -> Vec<i64> {
        store.users.iter().map(|u| u.id).collect()
    }

    /// The owning account of each row, in order.
    fn owners<T>(rows: &[T], owner: impl Fn(&T) -> i64) -> Vec<i64> {
        rows.iter().map(owner).collect()
    }

    #[test]
    fn erasing_an_account_removes_every_row_that_belongs_to_it() {
        let mut store = populated();
        store.erase_users(&HashSet::from([2]));

        assert_eq!(user_ids(&store), vec![1, 3, 4]);
        assert_eq!(
            store.friendships.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![34],
            "the friendship the account was part of goes with it"
        );
        assert_eq!(
            store.shares.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![341],
            "both shares on that friendship go, including the friend's share to the erased account"
        );
        assert_eq!(owners(&store.locations, |l| l.user_id), vec![1, 3, 4]);
        assert_eq!(owners(&store.check_ins, |c| c.user_id), vec![1, 3, 4]);
        assert_eq!(owners(&store.emergencies, |e| e.user_id), vec![1, 3, 4]);
        assert_eq!(
            owners(&store.location_history, |p| p.user_id),
            vec![1, 3, 4],
            "the private trail is erased with the account"
        );
        assert_eq!(
            owners(&store.place_notes, |n| n.user_id),
            vec![1, 3, 4],
            "private notes are erased with the account"
        );
        let mut keys: Vec<i64> = store.message_keys.keys().copied().collect();
        keys.sort_unstable();
        assert_eq!(keys, vec![1, 3, 4]);
        assert_eq!(
            store.messages.iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![3],
            "messages in either direction are erased; other conversations are kept"
        );
        assert_eq!(
            owners(&store.diagnostic_reports, |r| r.user_id.unwrap_or(0)),
            vec![1, 3, 4]
        );
        assert_eq!(owners(&store.admin_audit, |a| a.actor_id), vec![1, 3, 4]);
    }

    #[test]
    fn erasing_several_accounts_at_once_and_nobody_at_all() {
        let mut store = populated();
        store.erase_users(&HashSet::new());
        assert_eq!(
            user_ids(&store),
            vec![1, 2, 3, 4],
            "an empty set erases nothing"
        );
        assert_eq!(store.messages.len(), 3);

        store.erase_users(&HashSet::from([1, 4]));
        assert_eq!(user_ids(&store), vec![2, 3]);
        assert!(
            store.friendships.is_empty(),
            "each friendship involved one of them"
        );
        assert!(store.shares.is_empty());
        assert!(store.messages.is_empty());
    }

    #[test]
    fn a_report_without_an_account_is_not_an_account_row() {
        let mut store = populated();
        store.diagnostic_reports.push(DiagnosticReport {
            id: 9,
            user_id: None,
            username: None,
            category: "other".into(),
            message: "anonymous".into(),
            app_version: String::new(),
            platform: String::new(),
            status: "open".into(),
            created_at: "now".into(),
        });
        store.erase_users(&HashSet::from([1, 2, 3, 4]));
        assert_eq!(
            store.diagnostic_reports.len(),
            1,
            "a report with no account stays"
        );
    }
}
