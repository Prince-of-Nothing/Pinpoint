//! Battery-aware background sharing: which publish interval to use.
//!
//! Background sharing publishes the latest location on a fixed interval. This
//! module decides the interval actually used. Battery saver, chosen by the
//! person or applied automatically when the battery is low, never shares more
//! often than [`SAVER_INTERVAL_SECS`]. Nothing here reads the battery itself:
//! the platform writes the level to a small file, and [`parse_battery_percent`]
//! reads it. Where no bridge writes that file, the level is unknown and only the
//! person's own choice applies.

/// Shortest interval the background service accepts.
pub const MIN_INTERVAL_SECS: u64 = 15;
/// Longest interval the background service accepts.
pub const MAX_INTERVAL_SECS: u64 = 3600;
/// The least often battery saver shares: once every five minutes.
pub const SAVER_INTERVAL_SECS: u64 = 300;
/// At or below this battery level, saver applies automatically.
pub const LOW_BATTERY_PERCENT: u8 = 20;
/// File name of the battery level, inside the app data folder.
pub const BATTERY_FILE: &str = "battery.json";

/// The interval the background service should use. The configured interval is
/// kept within the service's limits. Saver mode, chosen or automatic, raises it
/// to at least [`SAVER_INTERVAL_SECS`], and never lowers it.
pub fn effective_interval_secs(
    configured: u64,
    saver_chosen: bool,
    battery_percent: Option<u8>,
) -> u64 {
    let base = configured.clamp(MIN_INTERVAL_SECS, MAX_INTERVAL_SECS);
    let low_battery = battery_percent.is_some_and(|percent| percent <= LOW_BATTERY_PERCENT);
    if saver_chosen || low_battery {
        base.max(SAVER_INTERVAL_SECS)
    } else {
        base
    }
}

/// Reads a battery level from the file the platform writes, which holds
/// `{"percent": 18}`. Anything else, including a value above 100, is unknown.
pub fn parse_battery_percent(raw: &str) -> Option<u8> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let percent = value.get("percent")?.as_u64()?;
    u8::try_from(percent).ok().filter(|p| *p <= 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configured_interval_is_kept_within_the_service_limits() {
        assert_eq!(effective_interval_secs(60, false, None), 60);
        assert_eq!(effective_interval_secs(1, false, None), MIN_INTERVAL_SECS);
        assert_eq!(
            effective_interval_secs(99_999, false, None),
            MAX_INTERVAL_SECS
        );
    }

    #[test]
    fn saver_chosen_raises_a_shorter_interval_to_five_minutes() {
        assert_eq!(effective_interval_secs(60, true, None), SAVER_INTERVAL_SECS);
        assert_eq!(
            effective_interval_secs(15, true, Some(90)),
            SAVER_INTERVAL_SECS
        );
    }

    #[test]
    fn saver_never_shares_less_often_than_a_longer_interval_the_person_chose() {
        assert_eq!(effective_interval_secs(1_200, true, None), 1_200);
        assert_eq!(effective_interval_secs(3_600, true, Some(5)), 3_600);
    }

    #[test]
    fn a_low_battery_applies_saver_automatically() {
        assert_eq!(
            effective_interval_secs(30, false, Some(20)),
            SAVER_INTERVAL_SECS
        );
        assert_eq!(
            effective_interval_secs(30, false, Some(5)),
            SAVER_INTERVAL_SECS
        );
        assert_eq!(
            effective_interval_secs(30, false, Some(21)),
            30,
            "just above the line"
        );
    }

    #[test]
    fn an_unknown_battery_level_does_not_apply_saver() {
        assert_eq!(effective_interval_secs(30, false, None), 30);
    }

    #[test]
    fn battery_file_contents_are_parsed_strictly() {
        assert_eq!(parse_battery_percent(r#"{"percent": 18}"#), Some(18));
        assert_eq!(parse_battery_percent(r#"{"percent": 0}"#), Some(0));
        assert_eq!(parse_battery_percent(r#"{"percent": 100}"#), Some(100));
        assert_eq!(
            parse_battery_percent(r#"{"percent": 101}"#),
            None,
            "above 100"
        );
        assert_eq!(
            parse_battery_percent(r#"{"percent": -3}"#),
            None,
            "negative"
        );
        assert_eq!(
            parse_battery_percent(r#"{"percent": "18"}"#),
            None,
            "not a number"
        );
        assert_eq!(parse_battery_percent(r#"{"level": 18}"#), None, "wrong key");
        assert_eq!(parse_battery_percent("not json"), None);
        assert_eq!(parse_battery_percent(""), None);
    }
}
