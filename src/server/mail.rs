//! Outbound mail for the one flow that needs it today: a code sent to a new
//! address before an account's email changes.
//!
//! Configured by environment variables. Without `PINPOINT_SMTP_HOST` the mailer
//! is off, and every flow that needs it refuses. A missing mail setting can
//! therefore never skip the verification.
//!
//! | variable | meaning |
//! | --- | --- |
//! | `PINPOINT_SMTP_HOST` | SMTP server; setting it turns mail on |
//! | `PINPOINT_SMTP_PORT` | port, default 587 |
//! | `PINPOINT_SMTP_TLS` | `starttls` (default), `tls` (implicit TLS) or `none` (plain text, development sinks only) |
//! | `PINPOINT_SMTP_FROM` | sender mailbox, such as `Pinpoint <no-reply@example.org>` |
//! | `PINPOINT_SMTP_USERNAME`, `PINPOINT_SMTP_PASSWORD` | optional SMTP login |
//!
//! Codes and passwords are never logged.

use std::sync::OnceLock;

use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsMode {
    /// Implicit TLS from the first byte (port 465 style).
    Implicit,
    /// STARTTLS, required before login (port 587 style). The default.
    StartTls,
    /// Plain text. Only for a local development mail sink.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub tls: TlsMode,
    pub from: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Reads the settings through `get`, so tests can supply them without touching
/// the process environment. `Ok(None)` means mail is off.
pub fn parse_config(get: impl Fn(&str) -> Option<String>) -> Result<Option<Config>, String> {
    let trimmed = |name: &str| {
        get(name)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let Some(host) = trimmed("PINPOINT_SMTP_HOST") else {
        return Ok(None);
    };
    let from = trimmed("PINPOINT_SMTP_FROM").unwrap_or_default();
    if from.parse::<Mailbox>().is_err() {
        return Err(
            "PINPOINT_SMTP_FROM must be a mailbox such as Pinpoint <no-reply@example.org>"
                .to_string(),
        );
    }
    let port = match trimmed("PINPOINT_SMTP_PORT") {
        Some(raw) => raw
            .parse::<u16>()
            .map_err(|_| "PINPOINT_SMTP_PORT must be a port number".to_string())?,
        None => 587,
    };
    let tls = match trimmed("PINPOINT_SMTP_TLS")
        .map(|v| v.to_ascii_lowercase())
        .as_deref()
    {
        None | Some("starttls") => TlsMode::StartTls,
        Some("tls") => TlsMode::Implicit,
        Some("none") => TlsMode::Plain,
        Some(_) => return Err("PINPOINT_SMTP_TLS must be starttls, tls or none".to_string()),
    };
    Ok(Some(Config {
        host,
        port,
        tls,
        from,
        username: trimmed("PINPOINT_SMTP_USERNAME"),
        password: trimmed("PINPOINT_SMTP_PASSWORD"),
    }))
}

pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    fn build(config: &Config) -> Result<Self, String> {
        let builder = match config.tls {
            TlsMode::Implicit => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)
                .map_err(|e| format!("SMTP relay setup failed: {e}"))?,
            TlsMode::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
                .map_err(|e| format!("SMTP STARTTLS setup failed: {e}"))?,
            TlsMode::Plain => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
        };
        let mut builder = builder.port(config.port);
        if let (Some(user), Some(pass)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }
        let from = config
            .from
            .parse::<Mailbox>()
            .map_err(|_| "PINPOINT_SMTP_FROM is not a mailbox".to_string())?;
        Ok(Self {
            transport: builder.build(),
            from,
        })
    }

    /// Sends the one-time code for an email change. The code is never logged.
    pub async fn send_email_change_code(
        &self,
        to: &str,
        code: &str,
        minutes: u32,
    ) -> Result<(), String> {
        let to = to
            .parse::<Mailbox>()
            .map_err(|_| "recipient is not a valid mailbox".to_string())?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject("Your Pinpoint code")
            .body(format!(
                "Your code to confirm the new email address on your Pinpoint account is {code}.\n\n\
                 It expires in {minutes} minutes. If you did not ask for this, ignore this message: \
                 nothing changes without the code."
            ))
            .map_err(|e| format!("message could not be built: {e}"))?;
        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| format!("SMTP send failed: {e}"))
    }

    /// Sends the one-time code for a password reset. The code is never logged.
    pub async fn send_password_reset_code(
        &self,
        to: &str,
        code: &str,
        minutes: u32,
    ) -> Result<(), String> {
        let message = reset_code_message(self.from.clone(), to, code, minutes)?;
        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| format!("SMTP send failed: {e}"))
    }

    /// Tells the old address that the account's email changed. The notice has no code and
    /// no link: it lets the owner of the old address spot a change they did not make.
    pub async fn send_email_changed_notice(&self, to: &str) -> Result<(), String> {
        let message = changed_notice(self.from.clone(), to)?;
        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| format!("SMTP send failed: {e}"))
    }
}

/// The mail that carries a password-reset code: plain text, the code and its lifetime.
fn reset_code_message(from: Mailbox, to: &str, code: &str, minutes: u32) -> Result<Message, String> {
    let to = to
        .parse::<Mailbox>()
        .map_err(|_| "recipient is not a valid mailbox".to_string())?;
    Message::builder()
        .from(from)
        .to(to)
        .subject("Your Pinpoint password reset code")
        .body(format!(
            "Your code to set a new password on your Pinpoint account is {code}.\n\n\
             It expires in {minutes} minutes. If you did not ask for this, ignore this message: \
             your password does not change without the code."
        ))
        .map_err(|e| format!("message could not be built: {e}"))
}

/// The notice sent to the old address after a change: plain text, no code and no link.
fn changed_notice(from: Mailbox, to: &str) -> Result<Message, String> {
    let to = to
        .parse::<Mailbox>()
        .map_err(|_| "recipient is not a valid mailbox".to_string())?;
    Message::builder()
        .from(from)
        .to(to)
        .subject("Your Pinpoint email was changed")
        .body(
            "The email address on your Pinpoint account was just changed. If you did not \
             change it, sign in, change your password, and tell whoever runs this Pinpoint server."
                .to_string(),
        )
        .map_err(|e| format!("message could not be built: {e}"))
}

static MAILER: OnceLock<Option<Mailer>> = OnceLock::new();

/// The process-wide mailer, built once from the environment. `None` when mail
/// is off or its settings are invalid. An invalid setting is logged once.
pub fn mailer() -> Option<&'static Mailer> {
    MAILER
        .get_or_init(|| match parse_config(|name| std::env::var(name).ok()) {
            Ok(Some(config)) => match Mailer::build(&config) {
                Ok(mailer) => Some(mailer),
                Err(error) => {
                    tracing::error!("mail is off: {error}");
                    None
                }
            },
            Ok(None) => None,
            Err(error) => {
                tracing::error!("mail is off: {error}");
                None
            }
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    #[test]
    fn mail_is_off_without_a_host() {
        assert_eq!(parse_config(env(&[])), Ok(None));
        assert_eq!(
            parse_config(env(&[("PINPOINT_SMTP_HOST", "   ")])),
            Ok(None)
        );
    }

    #[test]
    fn defaults_are_port_587_with_starttls() {
        let config = parse_config(env(&[
            ("PINPOINT_SMTP_HOST", "smtp.example.org"),
            ("PINPOINT_SMTP_FROM", "Pinpoint <no-reply@example.org>"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.port, 587);
        assert_eq!(config.tls, TlsMode::StartTls);
        assert_eq!(config.username, None);
    }

    #[test]
    fn plain_text_needs_an_explicit_choice() {
        let config = parse_config(env(&[
            ("PINPOINT_SMTP_HOST", "sink"),
            ("PINPOINT_SMTP_PORT", "2525"),
            ("PINPOINT_SMTP_TLS", "none"),
            ("PINPOINT_SMTP_FROM", "no-reply@example.org"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.port, 2525);
        assert_eq!(config.tls, TlsMode::Plain);
    }

    #[test]
    fn bad_settings_turn_mail_off_with_a_reason() {
        let base = [
            ("PINPOINT_SMTP_HOST", "smtp.example.org"),
            ("PINPOINT_SMTP_FROM", "no-reply@example.org"),
        ];
        let with = |extra: (&str, &str)| {
            let mut all = base.to_vec();
            all.push(extra);
            parse_config(env(&all))
        };
        assert!(with(("PINPOINT_SMTP_PORT", "70000")).is_err());
        assert!(with(("PINPOINT_SMTP_TLS", "maybe")).is_err());
        assert!(parse_config(env(&[
            ("PINPOINT_SMTP_HOST", "smtp.example.org"),
            ("PINPOINT_SMTP_FROM", "not a mailbox"),
        ]))
        .is_err());
    }

    #[test]
    fn the_change_notice_goes_to_the_old_address_without_a_code_or_a_link() {
        let from: Mailbox = "Pinpoint <no-reply@example.org>".parse().unwrap();
        let message = changed_notice(from, "old@example.org").unwrap();
        let text = String::from_utf8_lossy(&message.formatted()).into_owned();
        assert!(text.contains("Subject: Your Pinpoint email was changed"));
        assert!(text.contains("To: old@example.org"));
        assert!(!text.contains("http"), "the notice carries no link");
        assert!(!text.contains("code"), "the notice carries no code");
    }

    #[test]
    fn the_reset_mail_carries_the_code_and_its_lifetime() {
        let from: Mailbox = "Pinpoint <no-reply@example.org>".parse().unwrap();
        let message = reset_code_message(from, "owner@example.org", "482913", 15).unwrap();
        let text = String::from_utf8_lossy(&message.formatted()).into_owned();
        assert!(text.contains("Subject: Your Pinpoint password reset code"));
        assert!(text.contains("To: owner@example.org"));
        assert!(text.contains("482913"), "the code is in the mail");
        assert!(text.contains("15 minutes"), "the lifetime is in the mail");
        assert!(!text.contains("http"), "the mail carries no link");
    }
}
