//! Human-friendly usernames for every account.
//!
//! Anonymous accounts have no usable email, so friends add them by username.
//! A new account gets a random handle when it is created, such as
//! `calm-otter-4829173`, and that handle is stored in the username column
//! (`new_handle`). Accounts created before that keep the name derived from
//! their id (`username_for`), such as `calm-otter-42`, until they choose one.
//! The word lists are deliberately small and safe; the number supplies the
//! uniqueness, not the words.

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

/// Handle for an account created now: a random pair of words and a random
/// seven-digit number, such as `calm-otter-4829173`. Nothing in it counts up
/// with the account id. It ends in digits, which `validate_chosen` reserves for
/// generated names, so a chosen name can never equal it. The caller makes it
/// unique (see `AppState::new_account_handle`).
pub fn new_handle() -> String {
    let adjective = ADJECTIVES[rand::random::<usize>() % ADJECTIVES.len()];
    let noun = NOUNS[rand::random::<usize>() % NOUNS.len()];
    let number = 1_000_000 + rand::random::<u32>() % 9_000_000;
    format!("{adjective}-{noun}-{number}")
}

/// The name an account created before random handles has: derived from its
/// id. `id` is unique, so the number guarantees no collisions even when two
/// accounts pick the same adjective/noun pair. Kept so those accounts do not
/// change name.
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
    fn new_handles_are_random_and_cannot_be_chosen() {
        let handles: std::collections::HashSet<String> = (0..200).map(|_| new_handle()).collect();
        assert_eq!(handles.len(), 200, "fresh handles should all differ");
        for handle in &handles {
            let number = handle.rsplit('-').next().unwrap_or("");
            assert_eq!(number.len(), 7, "{handle} ends in seven digits");
            assert!(number.chars().all(|c| c.is_ascii_digit()), "{handle}");
            assert!(
                validate_chosen(handle).is_err(),
                "{handle} is reserved for generated names"
            );
        }
    }

    #[test]
    fn new_handles_do_not_count_up_with_the_id() {
        // A new account's handle is never the name an account with a small id
        // used to get, so a newcomer cannot be guessed from its id.
        for id in 1..=500 {
            assert!(!new_handle().ends_with(&format!("-{id}")));
        }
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
            admin_reset_pending: false,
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
            admin_reset_pending: false,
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
