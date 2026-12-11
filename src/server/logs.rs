//! Log output for the HTTP service binaries.
//!
//! Text is the default, as before. `PINPOINT_LOG_FORMAT=json` writes one JSON object per line,
//! which log collectors parse without a custom rule. Both formats go to stdout, as they did
//! when every binary called `tracing_subscriber::fmt::init` directly.

/// The format a service writes its log lines in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

/// The format named by `PINPOINT_LOG_FORMAT`. `json` in any letter case selects JSON. Any
/// other value, or no value, selects text, so a typo cannot silence the logs.
pub fn log_format_from(value: Option<&str>) -> LogFormat {
    match value.map(|v| v.trim().to_ascii_lowercase()) {
        Some(format) if format == "json" => LogFormat::Json,
        _ => LogFormat::Text,
    }
}

/// Install the global log subscriber for a service binary. Call it once, at startup.
pub fn init_logs() {
    let format = log_format_from(std::env::var("PINPOINT_LOG_FORMAT").ok().as_deref());
    match format {
        LogFormat::Json => tracing_subscriber::fmt().json().init(),
        LogFormat::Text => tracing_subscriber::fmt::init(),
    }
}

#[cfg(test)]
mod tests {
    use super::{log_format_from, LogFormat};

    #[test]
    fn json_is_chosen_in_any_case_and_everything_else_is_text() {
        assert_eq!(log_format_from(Some("json")), LogFormat::Json);
        assert_eq!(log_format_from(Some(" JSON ")), LogFormat::Json);
        assert_eq!(log_format_from(Some("text")), LogFormat::Text);
        assert_eq!(log_format_from(Some("jsn")), LogFormat::Text);
        assert_eq!(log_format_from(Some("")), LogFormat::Text);
        assert_eq!(log_format_from(None), LogFormat::Text);
    }
}
