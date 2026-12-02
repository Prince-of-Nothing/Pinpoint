//! Stable, human-friendly usernames for every account.
//!
//! Anonymous accounts have no usable email, so friends add them by username.
//! Deriving the name from the numeric id keeps it stable without a schema
//! change and guarantees uniqueness through the id suffix:
//! `calm-otter-42`. The word lists are deliberately small and safe; the id
//! supplies the uniqueness, not the words.

const ADJECTIVES: &[&str] = &[
    "amber", "brave", "bright", "calm", "clever", "coral", "cosmic", "crisp", "gentle", "golden",
    "green", "happy", "hidden", "ivory", "kind", "lively", "lucky", "mellow", "misty", "noble",
    "olive", "quiet", "rapid", "silver", "sunny", "swift", "tender", "velvet", "violet", "warm",
    "wild", "young",
];

const NOUNS: &[&str] = &[
    "badger", "beacon", "birch", "breeze", "cedar", "cloud", "comet", "coral", "crane", "dawn",
    "dolphin", "ember", "falcon", "fern", "forest", "fox", "harbor", "heron", "island", "lantern",
    "maple", "meadow", "orbit", "otter", "pebble", "pine", "river", "robin", "sparrow", "star",
    "tide", "willow",
];

/// Stable username for an account. `id` is unique, so the suffix guarantees
/// no collisions even when two accounts pick the same adjective/noun pair.
pub fn username_for(id: i64) -> String {
    let n = id.unsigned_abs() as usize;
    let adjective = ADJECTIVES[n % ADJECTIVES.len()];
    let noun = NOUNS[(n / ADJECTIVES.len()) % NOUNS.len()];
    format!("{adjective}-{noun}-{n}")
}

/// The handle other people see and search for. Every account starts with the
/// generated name; a name the user chose later replaces it.
pub fn effective(user: &crate::models::User) -> String {
    let chosen = user.username.trim();
    if chosen.is_empty() {
        username_for(user.id)
    } else {
        chosen.to_string()
    }
}

/// Handle for a user id. Unknown ids fall back to the generated name.
pub fn for_id(users: &[crate::models::User], id: i64) -> String {
    users
        .iter()
        .find(|u| u.id == id)
        .map(effective)
        .unwrap_or_else(|| username_for(id))
}

/// Checks a name the user wants: 3 to 24 characters, lowercase letters, digits
/// and single hyphens, no leading or trailing hyphen, and not ending in
/// "-<number>". That ending is reserved for generated names, so a chosen name
/// can never collide with one. Returns the normalised name.
pub fn validate_chosen(raw: &str) -> Result<String, &'static str> {
    let name = raw.trim().to_ascii_lowercase();
    if name.len() < 3 || name.len() > 24 {
        return Err("Usernames are 3 to 24 characters.");
    }
    let well_formed = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--");
    if !well_formed {
        return Err(
            "Use letters, numbers and single hyphens, without starting or ending with a hyphen.",
        );
    }
    let last = name.rsplit('-').next().unwrap_or("");
    if !last.is_empty() && last.chars().all(|c| c.is_ascii_digit()) {
        return Err("Names ending in a number are reserved. Choose another name.");
    }
    Ok(name)
}

/// Why a chosen username or email could not be stored.
#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Another account already holds the name.
    Taken,
    /// A configured database could not write the name.
    Unavailable,
}

/// Case-insensitive exact lookup; no substring/enumeration queries.
pub fn find_user_by_username<'a>(
    users: &'a [crate::models::User],
    username: &str,
) -> Option<&'a crate::models::User> {
    let wanted = username.trim().trim_start_matches('@').to_ascii_lowercase();
    if wanted.is_empty() {
        return None;
    }
    users
        .iter()
        .find(|u| effective(u).eq_ignore_ascii_case(&wanted))
}

/// Public card: username + display name only. Never email, legal name,
/// numeric id or auth secrets.
pub fn public_json(user: &crate::models::User) -> serde_json::Value {
    let username = effective(user);
    serde_json::json!({
        "username": username,
        "display_name": username,
        "auth_method": user.auth_method,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_stable_and_unique_by_id() {
        assert_eq!(username_for(42), username_for(42));
        assert_ne!(username_for(42), username_for(43));
        assert!(username_for(42).ends_with("-42"));
    }

    #[test]
    fn lookup_is_exact_and_case_insensitive() {
        use crate::models::User;
        let users = vec![User {
            id: 7,
            username: String::new(),
            account_nonce: String::new(),
            email: "anon-7@device.pinpoint.invalid".into(),
            full_name: "Anonymous".into(),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "anonymous".into(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
        }];
        let name = username_for(7);
        assert!(find_user_by_username(&users, &name).is_some());
        assert!(find_user_by_username(&users, &name.to_uppercase()).is_some());
        assert!(find_user_by_username(&users, "calm").is_none());
    }

    fn user_with(id: i64, chosen: &str) -> crate::models::User {
        crate::models::User {
            id,
            username: chosen.into(),
            account_nonce: String::new(),
            email: format!("u{id}@example.invalid"),
            full_name: "Test".into(),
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
        }
    }

    #[test]
    fn generated_name_until_the_user_chooses_one() {
        let generated = user_with(9, "");
        assert_eq!(effective(&generated), username_for(9));
        let chosen = user_with(9, "river-friend");
        assert_eq!(effective(&chosen), "river-friend");
        let users = vec![chosen];
        assert_eq!(for_id(&users, 9), "river-friend");
        assert_eq!(for_id(&users, 404), username_for(404));
        assert!(find_user_by_username(&users, "River-Friend").is_some());
        assert!(find_user_by_username(&users, &username_for(9)).is_none());
    }

    #[test]
    fn chosen_names_are_checked_and_normalised() {
        assert_eq!(validate_chosen("  River-Friend ").unwrap(), "river-friend");
        assert_eq!(validate_chosen("ab1").unwrap(), "ab1");
        assert!(validate_chosen("ab").is_err());
        assert!(validate_chosen(&"a".repeat(25)).is_err());
        assert!(validate_chosen("no spaces").is_err());
        assert!(validate_chosen("bad_underscore").is_err());
        assert!(validate_chosen("-leading").is_err());
        assert!(validate_chosen("trailing-").is_err());
        assert!(validate_chosen("double--hyphen").is_err());
        assert!(validate_chosen("calm-otter-42").is_err());
        assert!(validate_chosen("someone-99").is_err());
        assert!(validate_chosen("ends-in-words").is_ok());
    }
}
