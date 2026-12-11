//! HTTP client for the Pinpoint API.
//!
//! Contract notes, verified against `backend/internal/handlers`:
//!
//! * Session cookie auth (`session_id`) plus the double-submit CSRF header
//!   (`X-CSRF-Token`) are required for every unsafe request (POST/PUT/PATCH/
//!   DELETE) once a session exists; GETs authenticate with the cookie alone.
//! * `POST /api/v1/auth/login` and `/register` answer with
//!   `{access_token, csrf_token, user}` and set both cookies.
//! * Errors use the `{error: {code, message, fields}}` envelope.
//! * Plain HTTP is accepted only for loopback development URLs; anything
//!   else must be HTTPS (fail closed â€” see ADR-0006).

use crate::models::{
    AdminAuditEntry, CheckIn, DiagnosticReport, EmailChange, EmergencyAlert, FriendLocation,
    Friendship, LocationPoint, LocationShare, LoginResponse, Message, MessageConversation,
    MessageThread, PlaceNote, SessionInfo, User,
};
use crate::osm::{MapCapabilities, Route, SearchPlace};
use crate::security::message_crypto::{MessagePublicBundle, SealedMessage};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

/// Validates the backend URL before any request can be issued.
///
/// HTTP is allowed only for loopback hosts (`localhost`, `127.0.0.1`,
/// `::1`) so development keeps working while releases are forced onto TLS.
/// Internal container deployments may opt in explicitly with
/// `PINPOINT_ALLOW_PLAINTEXT_HOSTS=gateway,server` (comma-separated exact
/// hostnames); there is no wildcard and HTTPS remains the default.
pub fn validate_backend_url(raw: &str) -> anyhow::Result<Url> {
    let allowed = std::env::var("PINPOINT_ALLOW_PLAINTEXT_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect::<Vec<_>>();
    validate_backend_url_with_allowlist(raw, &allowed)
}

fn validate_backend_url_with_allowlist(raw: &str, allowed: &[String]) -> anyhow::Result<Url> {
    let url = Url::parse(raw.trim()).map_err(|e| anyhow::anyhow!("invalid backend URL: {e}"))?;
    match url.scheme() {
        "https" => Ok(url),
        "http" => {
            let host = match url.host() {
                Some(url::Host::Domain(d)) => d.to_ascii_lowercase(),
                Some(url::Host::Ipv4(ip)) => ip.to_string(),
                Some(url::Host::Ipv6(ip)) => ip.to_string(),
                None => String::new(),
            };
            let loopback = match url.host() {
                Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
                Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                None => false,
            };
            // Android emulator host loopback. Debug-only: release APKs must
            // use HTTPS (the manifest also disables cleartext in release).
            let android_emulator =
                cfg!(all(target_os = "android", debug_assertions)) && host == "10.0.2.2";
            if loopback || android_emulator || allowed.iter().any(|h| h == &host) {
                Ok(url)
            } else {
                Err(anyhow::anyhow!(
                    "refusing plain HTTP to non-loopback backend \"{}\": use HTTPS outside local development",
                    url.as_str()
                ))
            }
        }
        other => Err(anyhow::anyhow!(
            "unsupported backend URL scheme \"{}\" (expected http or https)",
            other
        )),
    }
}

#[derive(Debug, Clone)]
struct Session {
    /// `name=value` pairs harvested from `Set-Cookie` response headers.
    cookies: Vec<String>,
    /// Double-submit token from the login body or `X-CSRF-Token` header.
    csrf_token: Option<String>,
}

/// Serialisable session material persisted in the OS keychain. It contains
/// only the opaque cookie and CSRF token — never a password or email.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub cookies: Vec<String>,
    #[serde(default)]
    pub csrf_token: Option<String>,
}

impl SessionSnapshot {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(raw: &str) -> anyhow::Result<Self> {
        let snapshot: Self = serde_json::from_str(raw)?;
        if snapshot.cookies.is_empty() {
            anyhow::bail!("session snapshot has no cookies");
        }
        Ok(snapshot)
    }
}

pub struct ApiClient {
    backend_url: String,
    http: reqwest::Client,
    /// Client for live streams (ADR 0030). It has no total timeout, because a stream stays
    /// open for hours; the read timeout is what notices a dead connection.
    stream_http: reqwest::Client,
    session: Arc<Mutex<Option<Session>>>,
}

impl ApiClient {
    /// Builds a client for `backend_url`, rejecting transports that do not
    /// meet the minimum transport policy.
    pub fn new(backend_url: impl Into<String>) -> anyhow::Result<Self> {
        let raw = backend_url.into();
        let url = validate_backend_url(&raw)?;
        // Normalize to the parsed form (no trailing slash surprises).
        let backend_url = url.as_str().trim_end_matches('/').to_string();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;
        // The server sends a comment every 20 s, so 60 s of silence means the connection is gone.
        let stream_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            backend_url,
            http,
            stream_http,
            session: Arc::new(Mutex::new(None)),
        })
    }

    pub fn backend_url(&self) -> &str {
        &self.backend_url
    }

    /// Open a live event stream (ADR 0030), such as `/api/v1/messages/stream`. Returns once
    /// the headers arrive; the body keeps streaming until the caller drops it.
    pub async fn open_stream(&self, path: &str) -> anyhow::Result<reqwest::Response> {
        let url = format!("{}{}", self.backend_url, path);
        let mut request = self
            .stream_http
            .get(&url)
            .header("Accept", "text/event-stream");
        if let Some(session) = self.session_snapshot() {
            if !session.cookies.is_empty() {
                request = request.header("Cookie", session.cookies.join("; "));
            }
        }
        let response = request.send().await?;
        let status = response.status();
        let event_stream = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/event-stream"));
        if !status.is_success() || !event_stream {
            anyhow::bail!("live updates answered {status} without an event stream");
        }
        Ok(response)
    }

    /// True while a session cookie (and therefore an authenticated client
    /// state) is held locally. Cleared only after a confirmed logout or a
    /// password change that revokes server-side sessions.
    pub fn session_active(&self) -> bool {
        self.session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    fn store_session(&self, session: Option<Session>) {
        *self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = session;
    }

    fn session_snapshot(&self) -> Option<Session> {
        self.session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Export opaque session material for keychain persistence.
    pub fn export_session(&self) -> Option<String> {
        let session = self.session_snapshot()?;
        Some(
            SessionSnapshot {
                cookies: session.cookies,
                csrf_token: session.csrf_token,
            }
            .to_json(),
        )
    }

    /// Import a previously persisted session snapshot. Fails closed when the
    /// blob is malformed or contains no cookies.
    pub fn import_session(&self, raw: &str) -> anyhow::Result<()> {
        let snapshot = SessionSnapshot::from_json(raw)?;
        self.store_session(Some(Session {
            cookies: snapshot.cookies,
            csrf_token: snapshot.csrf_token,
        }));
        Ok(())
    }

    /// Issues a request, attaching the session cookie on every request and
    /// the CSRF header on unsafe methods. The session lock is never held
    /// across an `.await`.
    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> anyhow::Result<reqwest::Response> {
        let url = format!("{}{}", self.backend_url, path);
        let mut request = self.http.request(method.clone(), &url);

        if let Some(session) = self.session_snapshot() {
            if !session.cookies.is_empty() {
                request = request.header("Cookie", session.cookies.join("; "));
            }
            let unsafe_method = matches!(
                method,
                reqwest::Method::POST
                    | reqwest::Method::PUT
                    | reqwest::Method::PATCH
                    | reqwest::Method::DELETE
            );
            if unsafe_method {
                if let Some(csrf) = session.csrf_token {
                    request = request.header("X-CSRF-Token", csrf);
                }
            }
        }

        if let Some(b) = body {
            request = request.json(&b);
        }

        Ok(request.send().await?)
    }

    /// Converts a non-success response into a readable error built from the
    /// API's error envelope (never leaks internals beyond code+message).
    async fn check(
        response: reqwest::Response,
        fallback: &str,
    ) -> anyhow::Result<reqwest::Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let text = response.text().await.unwrap_or_default();
        Err(anyhow::anyhow!(format_api_error(status, &text, fallback)))
    }

    /// Reads session material from a successful login/register response.
    fn capture_session(
        &self,
        headers: &reqwest::header::HeaderMap,
        body: &LoginResponse,
    ) -> anyhow::Result<()> {
        let cookies: Vec<String> = headers
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|s| s.split(';').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();

        // Fail closed: a 200 without a session cookie means the local state
        // would silently be unauthenticated on the next request.
        if cookies.is_empty() {
            return Err(anyhow::anyhow!(
                "server accepted the credentials but issued no session cookie"
            ));
        }

        let header_csrf = headers
            .get("X-CSRF-Token")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let csrf_token = body.csrf_token.clone().or(header_csrf);

        self.store_session(Some(Session {
            cookies,
            csrf_token,
        }));
        Ok(())
    }

    pub async fn login(&self, email: &str, password: &str) -> anyhow::Result<User> {
        self.login_with_totp(email, password, None).await
    }

    /// Login with an optional TOTP code. MFA-enabled accounts need the
    /// 6-digit code in the request body; non-MFA accounts ignore it.
    pub async fn login_with_totp(
        &self,
        email: &str,
        password: &str,
        totp: Option<&str>,
    ) -> anyhow::Result<User> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/login",
                Some(login_body(email, password, totp)),
            )
            .await?;
        let response = Self::check(response, "Login failed").await?;

        let headers = response.headers().clone();
        let body: LoginResponse = response
            .json()
            .await
            .map_err(|_| anyhow::anyhow!("Login failed: unexpected response body"))?;
        self.capture_session(&headers, &body)?;
        Ok(body.user)
    }

    pub async fn register(
        &self,
        email: &str,
        password: &str,
        full_name: &str,
    ) -> anyhow::Result<User> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/register",
                Some(serde_json::json!({
                    "email": email,
                    "password": password,
                    "full_name": full_name
                })),
            )
            .await?;
        let response = Self::check(response, "Registration failed").await?;

        let headers = response.headers().clone();
        let body: LoginResponse = response
            .json()
            .await
            .map_err(|_| anyhow::anyhow!("Registration failed: unexpected response body"))?;
        self.capture_session(&headers, &body)?;
        Ok(body.user)
    }

    /// Confirms logout with the server before dropping local session state;
    /// a failed revocation keeps the session so the client never claims a
    /// logout that did not happen.
    pub async fn logout(&self) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::POST, "/api/v1/auth/logout", None)
            .await?;
        let response = Self::check(response, "Logout failed").await?;
        let _ = response;
        self.store_session(None);
        Ok(())
    }

    /// `GET /api/v1/auth/me` — current user for session resume.
    pub async fn me(&self) -> anyhow::Result<User> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/auth/me", None)
            .await?;
        let response = Self::check(response, "Session expired").await?;
        Ok(response.json().await?)
    }

    /// `POST /api/v1/auth/anonymous` — device-bound account plus recovery code.
    pub async fn anonymous(&self, device_name: &str) -> anyhow::Result<(User, String)> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/anonymous",
                Some(serde_json::json!({ "device_name": device_name })),
            )
            .await?;
        let response = Self::check(response, "Anonymous sign-in failed").await?;
        let headers = response.headers().clone();
        let body: AnonymousResponse = response.json().await?;
        let login = LoginResponse {
            access_token: String::new(),
            csrf_token: body.csrf_token.clone(),
            user: body.user.clone(),
        };
        self.capture_session(&headers, &login)?;
        Ok((body.user, body.recovery_code))
    }

    /// `POST /api/v1/auth/anonymous/recover` — rotate and restore via code.
    pub async fn recover_account(&self, recovery_code: &str) -> anyhow::Result<(User, String)> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/anonymous/recover",
                Some(serde_json::json!({ "recovery_code": recovery_code })),
            )
            .await?;
        let response = Self::check(response, "Recovery failed").await?;
        let headers = response.headers().clone();
        let body: AnonymousResponse = response.json().await?;
        let login = LoginResponse {
            access_token: String::new(),
            csrf_token: body.csrf_token.clone(),
            user: body.user.clone(),
        };
        self.capture_session(&headers, &login)?;
        Ok((body.user, body.recovery_code))
    }

    /// `GET /api/v1/auth/sessions` — active sessions for the current user.
    pub async fn list_sessions(&self) -> anyhow::Result<Vec<SessionInfo>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/auth/sessions", None)
            .await?;
        let response = Self::check(response, "Failed to load sessions").await?;
        let body: SessionsResponse = response.json().await?;
        Ok(body.sessions)
    }

    /// `DELETE /api/v1/auth/sessions/:id` — revoke a session by id prefix.
    pub async fn revoke_session(&self, id: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/auth/sessions/{}", urlencoding(id)),
                None,
            )
            .await?;
        Self::check(response, "Failed to revoke session").await?;
        Ok(())
    }

    /// `POST /api/v1/auth/logout-all` — revoke every session and clear local.
    pub async fn logout_all(&self) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::POST, "/api/v1/auth/logout-all", None)
            .await?;
        let result = Self::check(response, "Sign out everywhere failed").await;
        self.store_session(None);
        result.map(|_| ())
    }

    /// `POST /api/v1/diagnostics/report` — PII-free user-initiated report.
    pub async fn submit_diagnostic(
        &self,
        category: &str,
        message: &str,
        platform: &str,
    ) -> anyhow::Result<i64> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/diagnostics/report",
                Some(serde_json::json!({
                    "category": category,
                    "message": message,
                    "platform": platform,
                })),
            )
            .await?;
        let response = Self::check(response, "Diagnostic report failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(body["id"].as_i64().unwrap_or(0))
    }

    /// MFA: start enrolment; returns (base32 manual key, otpauth_uri). The key falls back
    /// to `secret` for a server that predates `manual_key`. The server asks for the current
    /// password first, so `password` is sent with the request.
    pub async fn mfa_enroll(&self, password: &str) -> anyhow::Result<(String, String)> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/mfa/enroll",
                Some(serde_json::json!({ "current_password": password })),
            )
            .await?;
        let response = Self::check(response, "MFA enrolment failed").await?;
        let body: serde_json::Value = response.json().await?;
        let key = body["manual_key"]
            .as_str()
            .or_else(|| body["secret"].as_str())
            .unwrap_or("");
        Ok((
            key.to_string(),
            body["otpauth_uri"].as_str().unwrap_or("").to_string(),
        ))
    }

    /// MFA: verify a 6-digit code; enables MFA server-side.
    pub async fn mfa_verify(&self, code: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/mfa/verify",
                Some(serde_json::json!({ "code": code })),
            )
            .await?;
        Self::check(response, "MFA verification failed").await?;
        Ok(())
    }

    pub async fn mfa_status(&self) -> anyhow::Result<bool> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/auth/mfa/status", None)
            .await?;
        let response = Self::check(response, "MFA status failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(body["mfa_enabled"].as_bool().unwrap_or(false))
    }

    /// MFA: disable with a current 6-digit code. A session alone is not
    /// enough, so a stolen cookie cannot remove the second factor.
    pub async fn mfa_disable(&self, code: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/mfa/disable",
                Some(serde_json::json!({ "code": code })),
            )
            .await?;
        Self::check(response, "MFA disable failed").await?;
        Ok(())
    }

    /// The email change waiting for its code, restored after a reload.
    /// `GET /api/v1/auth/email/change`.
    pub async fn email_change_status(&self) -> anyhow::Result<Option<EmailChange>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/auth/email/change", None)
            .await?;
        let response = Self::check(response, "Email change status failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(parse_email_change_status(&body))
    }

    /// Asks for a code at the new address. The server answers the same way for every address,
    /// so the caller cannot tell from the reply whether a code went out. Returns how many
    /// seconds the code lasts. `POST /api/v1/auth/email/change`.
    pub async fn request_email_change(
        &self,
        new_email: &str,
        current_password: &str,
        totp: Option<&str>,
    ) -> anyhow::Result<i64> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/email/change",
                Some(email_change_body(new_email, current_password, totp)),
            )
            .await?;
        let response = Self::check(response, "Email change could not be requested").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(body["expires_in_seconds"].as_i64().unwrap_or(15 * 60))
    }

    /// Applies the change with the code. The email changes only here.
    /// `POST /api/v1/auth/email/confirm`.
    pub async fn confirm_email_change(&self, code: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/auth/email/confirm",
                Some(serde_json::json!({ "code": code })),
            )
            .await?;
        Self::check(response, "Email change could not be confirmed").await?;
        Ok(())
    }

    /// Cancels the waiting change. `DELETE /api/v1/auth/email/change`.
    pub async fn cancel_email_change(&self) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::DELETE, "/api/v1/auth/email/change", None)
            .await?;
        Self::check(response, "Email change could not be cancelled").await?;
        Ok(())
    }

    /// Publish or rotate this device's public X25519/Ed25519 bundle.
    pub async fn publish_message_key(&self, bundle: &MessagePublicBundle) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::PUT,
                "/api/v1/messages/key",
                Some(serde_json::to_value(bundle)?),
            )
            .await?;
        Self::check(response, "Message key publish failed").await?;
        Ok(())
    }

    /// Fetch a friend's public bundle. `404` means the friend has not opened
    /// the messaging build yet; that is not an error.
    pub async fn get_message_key(
        &self,
        user_id: i64,
    ) -> anyhow::Result<Option<MessagePublicBundle>> {
        let response = self
            .request(
                reqwest::Method::GET,
                &format!("/api/v1/messages/key/{user_id}"),
                None,
            )
            .await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let response = Self::check(response, "Message key fetch failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(serde_json::from_value(body["key"].clone()).ok())
    }

    pub async fn send_message(
        &self,
        recipient_id: i64,
        sealed: &SealedMessage,
    ) -> anyhow::Result<Message> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/messages",
                Some(serde_json::json!({
                    "recipient_id": recipient_id,
                    "message": sealed,
                })),
            )
            .await?;
        let response = Self::check(response, "Message send failed").await?;
        let body: serde_json::Value = response.json().await?;
        serde_json::from_value(body["message"].clone())
            .map_err(|_| anyhow::anyhow!("The server returned an invalid message."))
    }

    pub async fn message_thread(
        &self,
        friend_id: i64,
        before_id: Option<i64>,
        limit: usize,
    ) -> anyhow::Result<MessageThread> {
        let mut uri = format!("/api/v1/messages/{friend_id}?limit={limit}");
        if let Some(before) = before_id {
            uri.push_str(&format!("&before_id={before}"));
        }
        let response = self.request(reqwest::Method::GET, &uri, None).await?;
        let response = Self::check(response, "Message thread failed").await?;
        let body: serde_json::Value = response.json().await?;
        serde_json::from_value(body)
            .map_err(|_| anyhow::anyhow!("The server returned an invalid message thread."))
    }

    pub async fn message_conversations(&self) -> anyhow::Result<Vec<MessageConversation>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/messages/conversations", None)
            .await?;
        let response = Self::check(response, "Message inbox failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(serde_json::from_value(body["conversations"].clone()).unwrap_or_default())
    }

    pub async fn mark_messages_read(&self, friend_id: i64) -> anyhow::Result<i64> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/messages/read",
                Some(serde_json::json!({ "friend_id": friend_id })),
            )
            .await?;
        let response = Self::check(response, "Mark messages read failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(body["updated"].as_i64().unwrap_or(0))
    }

    pub async fn unread_messages(&self) -> anyhow::Result<i64> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/messages/unread", None)
            .await?;
        let response = Self::check(response, "Unread messages failed").await?;
        let body: serde_json::Value = response.json().await?;
        Ok(body["unread"].as_i64().unwrap_or(0))
    }

    /// `POST /api/v1/auth/password/change` (revokes all sessions server-side,
    /// so local state is dropped) or `/password/force-change` when the server
    /// forced the rotation (`current_password` omitted).
    pub async fn change_password(
        &self,
        current_password: Option<&str>,
        new_password: &str,
        confirm_password: &str,
    ) -> anyhow::Result<bool> {
        let (path, body) = match current_password {
            Some(current) => (
                "/api/v1/auth/password/change",
                serde_json::json!({
                    "current_password": current,
                    "new_password": new_password,
                    "confirm_password": confirm_password
                }),
            ),
            None => (
                "/api/v1/auth/password/force-change",
                serde_json::json!({
                    "new_password": new_password,
                    "confirm_password": confirm_password
                }),
            ),
        };

        let response = self
            .request(reqwest::Method::POST, path, Some(body))
            .await?;
        let response = Self::check(response, "Password change failed").await?;
        let _ = response;

        // The regular change endpoint revokes every session for the user;
        // drop local state so the UI returns to the login screen. The
        // forced change keeps the current session alive.
        let revoked = current_password.is_some();
        if revoked {
            self.store_session(None);
        }
        Ok(revoked)
    }

    pub async fn get_friendships(&self) -> anyhow::Result<Vec<Friendship>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/friendships/", None)
            .await?;
        let response = Self::check(response, "Failed to fetch friendships").await?;
        Ok(response.json().await?)
    }

    pub async fn send_friend_request(&self, identifier: &str) -> anyhow::Result<()> {
        // Friends are added by username only; the server no longer accepts
        // an email address here.
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/friendships/",
                Some(serde_json::json!({ "receiver_username": identifier })),
            )
            .await?;
        Self::check(response, "Failed to send friend request").await?;
        Ok(())
    }

    pub async fn respond_to_friendship(&self, id: i64, action: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                &format!("/api/v1/friendships/{id}/respond"),
                Some(serde_json::json!({ "action": action })),
            )
            .await?;
        Self::check(response, "Failed to respond to friendship").await?;
        Ok(())
    }

    pub async fn get_location_shares(&self) -> anyhow::Result<Vec<LocationShare>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/shares", None)
            .await?;
        let response = Self::check(response, "Failed to fetch location shares").await?;
        Ok(response.json().await?)
    }

    pub async fn create_location_share(
        &self,
        friendship_id: i64,
        direction: &str,
        precision_level: &str,
    ) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/locations/shares",
                Some(serde_json::json!({
                    "friendship_id": friendship_id,
                    "direction": direction,
                    "precision_level": precision_level
                })),
            )
            .await?;
        Self::check(response, "Failed to create location share").await?;
        Ok(())
    }

    pub async fn update_location_share(
        &self,
        share_id: i64,
        is_active: Option<bool>,
        precision: Option<String>,
        duration_hours: Option<i64>,
        label: Option<String>,
    ) -> anyhow::Result<()> {
        let body = update_share_body(
            is_active,
            precision.as_deref(),
            duration_hours,
            label.as_deref(),
        );
        let response = self
            .request(
                reqwest::Method::PATCH,
                &format!("/api/v1/locations/shares/{share_id}"),
                Some(body),
            )
            .await?;
        Self::check(response, "Failed to update location share").await?;
        Ok(())
    }

    pub async fn get_friend_locations(&self) -> anyhow::Result<Vec<FriendLocation>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/friends", None)
            .await?;
        let response = Self::check(response, "Failed to fetch friend locations").await?;
        Ok(response.json().await?)
    }

    pub async fn publish_location(
        &self,
        latitude: f64,
        longitude: f64,
        accuracy: f64,
    ) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/locations/me",
                Some(serde_json::json!({
                    "latitude": latitude,
                    "longitude": longitude,
                    "accuracy": accuracy
                })),
            )
            .await?;
        Self::check(response, "Failed to publish location").await?;
        Ok(())
    }

    pub async fn get_my_location(&self) -> anyhow::Result<FriendLocation> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/me", None)
            .await?;
        let response = Self::check(response, "Failed to fetch my location").await?;
        Ok(response.json().await?)
    }

    pub async fn get_location_history(&self) -> anyhow::Result<Vec<LocationPoint>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/history", None)
            .await?;
        let response = Self::check(response, "Failed to fetch the daily trail").await?;
        Ok(response.json().await?)
    }

    pub async fn get_place_notes(&self) -> anyhow::Result<Vec<PlaceNote>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/notes", None)
            .await?;
        let response = Self::check(response, "Failed to fetch private notes").await?;
        Ok(response.json().await?)
    }

    pub async fn create_place_note(
        &self,
        latitude: f64,
        longitude: f64,
        label: &str,
        message: &str,
        photo: Option<&str>,
    ) -> anyhow::Result<PlaceNote> {
        let mut body = serde_json::json!({
            "latitude": latitude,
            "longitude": longitude,
            "label": label,
            "message": message,
        });
        if let Some(photo) = photo {
            body["photo"] = serde_json::Value::String(photo.to_string());
        }
        let response = self
            .request(reqwest::Method::POST, "/api/v1/locations/notes", Some(body))
            .await?;
        let response = Self::check(response, "Failed to save the private note").await?;
        Ok(response.json().await?)
    }

    pub async fn delete_place_note(&self, id: i64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/locations/notes/{id}"),
                None,
            )
            .await?;
        Self::check(response, "Failed to delete the private note").await?;
        Ok(())
    }

    pub async fn delete_share(&self, share_id: i64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/locations/shares/{share_id}"),
                None,
            )
            .await?;
        Self::check(response, "Failed to delete share").await?;
        Ok(())
    }

    pub async fn create_share_with_expiry(
        &self,
        friendship_id: i64,
        direction: &str,
        precision_level: &str,
        duration_hours: Option<i64>,
        label: Option<&str>,
    ) -> anyhow::Result<()> {
        let mut body = serde_json::json!({
            "friendship_id": friendship_id,
            "direction": direction,
            "precision_level": precision_level,
        });
        if let Some(h) = duration_hours {
            body["duration_hours"] = serde_json::Value::from(h);
        }
        if let Some(l) = label {
            body["label"] = serde_json::Value::String(l.to_string());
        }
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/locations/shares",
                Some(body),
            )
            .await?;
        Self::check(response, "Failed to create location share").await?;
        Ok(())
    }

    pub async fn delete_friendship(&self, id: i64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/friendships/{id}"),
                None,
            )
            .await?;
        Self::check(response, "Failed to remove friendship").await?;
        Ok(())
    }

    pub async fn list_users(&self) -> anyhow::Result<Vec<User>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/users/", None)
            .await?;
        let response = Self::check(response, "Failed to fetch users").await?;
        Ok(response.json().await?)
    }

    pub async fn search_users(&self, q: &str) -> anyhow::Result<Vec<User>> {
        let response = self
            .request(
                reqwest::Method::GET,
                &format!("/api/v1/users/search?q={}", urlencoding(q)),
                None,
            )
            .await?;
        let response = Self::check(response, "Failed to search users").await?;
        Ok(response.json().await?)
    }

    pub async fn update_user(&self, id: i64, body: serde_json::Value) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::PATCH,
                &format!("/api/v1/users/{id}"),
                Some(body),
            )
            .await?;
        Self::check(response, "Failed to update user").await?;
        Ok(())
    }

    pub async fn delete_user(&self, id: i64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/users/{id}"),
                None,
            )
            .await?;
        Self::check(response, "Failed to delete user").await?;
        Ok(())
    }

    /// `DELETE /api/v1/users/me` - self-service account deletion.
    pub async fn delete_my_account(
        &self,
        confirm: &str,
        current_password: Option<&str>,
    ) -> anyhow::Result<()> {
        let body = serde_json::json!({
            "confirm": confirm,
            "current_password": current_password,
        });
        let response = self
            .request(reqwest::Method::DELETE, "/api/v1/users/me", Some(body))
            .await?;
        Self::check(response, "Failed to delete account").await?;
        self.store_session(None);
        Ok(())
    }

    pub async fn admin_overview(&self) -> anyhow::Result<serde_json::Value> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/admin/overview", None)
            .await?;
        let response = Self::check(response, "Failed to load admin overview").await?;
        Ok(response.json().await?)
    }

    pub async fn admin_users(&self) -> anyhow::Result<Vec<serde_json::Value>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/admin/users", None)
            .await?;
        let response = Self::check(response, "Failed to load admin users").await?;
        let body: AdminUsersResponse = response.json().await?;
        Ok(body.users)
    }

    /// Admin-only account creation. The server stores the temporary password
    /// hash, sets `must_change_password`, and forces a rotation at first
    /// sign-in.
    pub async fn admin_create_user(
        &self,
        email: &str,
        full_name: &str,
        role: &str,
        password: &str,
    ) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/users/",
                Some(serde_json::json!({
                    "email": email,
                    "full_name": full_name,
                    "role": role,
                    "password": password,
                })),
            )
            .await?;
        Self::check(response, "Failed to create user").await?;
        Ok(())
    }

    pub async fn admin_update_user(&self, id: i64, body: serde_json::Value) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::PATCH,
                &format!("/api/v1/admin/users/{id}"),
                Some(body),
            )
            .await?;
        Self::check(response, "Failed to update admin user").await?;
        Ok(())
    }

    pub async fn admin_delete_user(&self, id: i64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                &format!("/api/v1/admin/users/{id}"),
                None,
            )
            .await?;
        Self::check(response, "Failed to delete admin user").await?;
        Ok(())
    }

    /// Admin-issued temporary password. The server forces a rotation at the
    /// next sign-in and revokes the target's sessions.
    pub async fn admin_reset_password(
        &self,
        id: i64,
        password: &str,
        reset_mfa: bool,
    ) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                &format!("/api/v1/admin/users/{id}/password"),
                Some(serde_json::json!({ "password": password, "reset_mfa": reset_mfa })),
            )
            .await?;
        Self::check(response, "Failed to reset the password").await?;
        Ok(())
    }

    pub async fn admin_diagnostics(
        &self,
        status: Option<&str>,
    ) -> anyhow::Result<(Vec<DiagnosticReport>, i64, i64)> {
        let path = match status.filter(|s| !s.is_empty()) {
            Some(status) => format!("/api/v1/admin/diagnostics?status={}", urlencoding(status)),
            None => "/api/v1/admin/diagnostics".to_string(),
        };
        let response = self.request(reqwest::Method::GET, &path, None).await?;
        let response = Self::check(response, "Failed to load diagnostics").await?;
        let body: AdminDiagnosticsResponse = response.json().await?;
        Ok((body.reports, body.total, body.open))
    }

    pub async fn admin_update_report(&self, id: i64, status: &str) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::PATCH,
                &format!("/api/v1/admin/diagnostics/{id}"),
                Some(serde_json::json!({ "status": status })),
            )
            .await?;
        Self::check(response, "Failed to triage diagnostic").await?;
        Ok(())
    }

    pub async fn admin_audit(&self) -> anyhow::Result<Vec<AdminAuditEntry>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/admin/audit", None)
            .await?;
        let response = Self::check(response, "Failed to load audit log").await?;
        let body: AdminAuditResponse = response.json().await?;
        Ok(body.entries)
    }

    pub async fn create_check_in(
        &self,
        lat: f64,
        lon: f64,
        note: &str,
        kind: &str,
    ) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/locations/check-ins",
                Some(serde_json::json!({
                    "latitude": lat, "longitude": lon, "note": note, "kind": kind
                })),
            )
            .await?;
        Self::check(response, "Failed to create check-in").await?;
        Ok(())
    }

    pub async fn list_check_ins(&self) -> anyhow::Result<Vec<CheckIn>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/check-ins", None)
            .await?;
        let response = Self::check(response, "Failed to fetch check-ins").await?;
        Ok(response.json().await?)
    }

    pub async fn trigger_emergency(&self, lat: f64, lon: f64) -> anyhow::Result<()> {
        let response = self
            .request(
                reqwest::Method::POST,
                "/api/v1/locations/emergency",
                Some(serde_json::json!({ "latitude": lat, "longitude": lon })),
            )
            .await?;
        Self::check(response, "Failed to trigger emergency").await?;
        Ok(())
    }

    pub async fn list_emergencies(&self) -> anyhow::Result<Vec<EmergencyAlert>> {
        let response = self
            .request(reqwest::Method::GET, "/api/v1/locations/emergency", None)
            .await?;
        let response = Self::check(response, "Failed to fetch emergencies").await?;
        Ok(response.json().await?)
    }

    /// `GET /map/capabilities` — which routing modes/avoid options the
    /// server-side OSRM deployment supports.
    pub async fn map_capabilities(&self) -> anyhow::Result<MapCapabilities> {
        let response = self
            .request(reqwest::Method::GET, "/map/capabilities", None)
            .await?;
        let response = Self::check(response, "Failed to load map capabilities").await?;
        Ok(response.json().await?)
    }

    /// `GET /map/search?q=&lat=&lon=&limit=` — backend-proxied Nominatim.
    pub async fn map_search(
        &self,
        q: &str,
        lat: Option<f64>,
        lon: Option<f64>,
        limit: usize,
    ) -> anyhow::Result<Vec<SearchPlace>> {
        if q.trim().chars().count() < 3 {
            anyhow::bail!("Search needs at least 3 characters.");
        }
        if lat.is_some() != lon.is_some() {
            anyhow::bail!("lat and lon must be supplied together.");
        }
        let mut path = format!(
            "/map/search?q={}&limit={}",
            urlencoding(q.trim()),
            limit.clamp(1, 10)
        );
        if let (Some(lat), Some(lon)) = (lat, lon) {
            path.push_str(&format!("&lat={lat:.6}&lon={lon:.6}"));
        }
        let response = self.request(reqwest::Method::GET, &path, None).await?;
        let response = Self::check(response, "Search failed").await?;
        let body: SearchResponse = response.json().await?;
        Ok(body.results)
    }

    /// `GET /map/reverse?lat=&lon=` — backend-proxied reverse geocoding.
    pub async fn map_reverse(&self, lat: f64, lon: f64) -> anyhow::Result<SearchPlace> {
        if !lat.is_finite() || !lon.is_finite() {
            anyhow::bail!("Coordinates must be finite.");
        }
        let path = format!("/map/reverse?lat={lat:.6}&lon={lon:.6}");
        let response = self.request(reqwest::Method::GET, &path, None).await?;
        let response = Self::check(response, "Reverse geocoding failed").await?;
        Ok(response.json().await?)
    }

    /// `GET /map/route` — backend-proxied OSRM with stops and exclusions.
    pub async fn map_route(
        &self,
        from: (f64, f64),
        to: (f64, f64),
        mode: &str,
        via: &[(f64, f64)],
        avoid: &[String],
        alternatives: bool,
    ) -> anyhow::Result<Vec<Route>> {
        if via.len() > 6 {
            anyhow::bail!("A route can have at most 6 stops.");
        }
        if avoid.len() > 3 {
            anyhow::bail!("At most 3 avoid classes are supported.");
        }
        let path = map_route_path(from, to, mode, via, avoid, alternatives);
        let response = self.request(reqwest::Method::GET, &path, None).await?;
        let response = Self::check(response, "Routing failed").await?;
        let body: RouteResponse = response.json().await?;
        Ok(body.routes)
    }
}

#[derive(serde::Deserialize)]
struct SearchResponse {
    results: Vec<SearchPlace>,
}

#[derive(serde::Deserialize)]
struct RouteResponse {
    routes: Vec<Route>,
}

#[derive(serde::Deserialize)]
struct SessionsResponse {
    sessions: Vec<SessionInfo>,
}

#[derive(serde::Deserialize)]
struct AnonymousResponse {
    user: User,
    recovery_code: String,
    #[serde(default)]
    csrf_token: Option<String>,
}

#[derive(serde::Deserialize)]
struct AdminUsersResponse {
    users: Vec<serde_json::Value>,
}

#[derive(serde::Deserialize)]
struct AdminDiagnosticsResponse {
    #[serde(default)]
    reports: Vec<DiagnosticReport>,
    #[serde(default)]
    total: i64,
    #[serde(default)]
    open: i64,
}

#[derive(serde::Deserialize)]
struct AdminAuditResponse {
    #[serde(default)]
    entries: Vec<AdminAuditEntry>,
}

fn update_share_body(
    is_active: Option<bool>,
    precision: Option<&str>,
    duration_hours: Option<i64>,
    label: Option<&str>,
) -> serde_json::Value {
    let mut body = serde_json::json!({});
    if let Some(active) = is_active {
        body["is_active"] = serde_json::Value::Bool(active);
    }
    if let Some(p) = precision {
        body["precision_level"] = serde_json::Value::String(p.to_string());
    }
    if let Some(hours) = duration_hours {
        body["duration_hours"] = serde_json::Value::Number(hours.into());
    }
    if let Some(label) = label {
        body["label"] = serde_json::Value::String(label.to_string());
    }
    body
}

fn login_body(email: &str, password: &str, totp: Option<&str>) -> serde_json::Value {
    match totp.map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => {
            serde_json::json!({ "email": email, "password": password, "totp": code })
        }
        None => serde_json::json!({ "email": email, "password": password }),
    }
}

/// The body of `POST /api/v1/auth/email/change`. The code goes in only when one was typed,
/// because the server reads it only for an account with MFA.
fn email_change_body(
    new_email: &str,
    current_password: &str,
    totp: Option<&str>,
) -> serde_json::Value {
    let mut body =
        serde_json::json!({ "new_email": new_email, "current_password": current_password });
    if let Some(code) = totp.map(str::trim).filter(|code| !code.is_empty()) {
        body["totp_code"] = serde_json::Value::String(code.to_string());
    }
    body
}

/// The waiting change from `GET /api/v1/auth/email/change`. `None` when no code is live.
fn parse_email_change_status(body: &serde_json::Value) -> Option<EmailChange> {
    if !body["pending"].as_bool().unwrap_or(false) {
        return None;
    }
    Some(EmailChange {
        new_email: body["new_email"].as_str()?.to_string(),
        expires_in_seconds: body["expires_in_seconds"].as_i64().unwrap_or(0),
    })
}

/// Build the `/map/route` query string. Kept pure so the encoding is
/// testable without a network call; commas/semicolons are legal in a query.
fn map_route_path(
    from: (f64, f64),
    to: (f64, f64),
    mode: &str,
    via: &[(f64, f64)],
    avoid: &[String],
    alternatives: bool,
) -> String {
    let mut path = format!(
        "/map/route?from_lat={:.6}&from_lon={:.6}&to_lat={:.6}&to_lon={:.6}&mode={}&alternatives={}",
        from.0,
        from.1,
        to.0,
        to.1,
        urlencoding(mode),
        alternatives
    );
    if !via.is_empty() {
        let encoded = via
            .iter()
            .map(|(lat, lon)| format!("{lat:.6},{lon:.6}"))
            .collect::<Vec<_>>()
            .join(";");
        path.push_str(&format!("&via={encoded}"));
    }
    if !avoid.is_empty() {
        path.push_str(&format!("&avoid={}", avoid.join(",")));
    }
    path
}

fn urlencoding(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Renders the API's `{error: {code, message, fields}}` envelope as a
/// single readable line; falls back to a truncated body snippet so the UI
/// never shows a full HTML/JSON dump.
fn format_api_error(status: reqwest::StatusCode, body: &str, fallback: &str) -> String {
    #[derive(serde::Deserialize)]
    struct ErrorEnvelope {
        error: ErrorDetail,
    }
    #[derive(serde::Deserialize)]
    struct ErrorDetail {
        #[serde(default)]
        code: Option<String>,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        fields: Option<serde_json::Map<String, serde_json::Value>>,
    }

    if let Ok(envelope) = serde_json::from_str::<ErrorEnvelope>(body) {
        let code = envelope.error.code.unwrap_or_default();
        let message = envelope
            .error
            .message
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| fallback.to_string());
        let mut line = if code.is_empty() {
            message
        } else {
            format!("{code}: {message}")
        };
        if let Some(fields) = envelope.error.fields {
            let mut parts: Vec<String> = Vec::new();
            for (field, errors) in fields {
                match errors {
                    serde_json::Value::Array(list) => {
                        let msgs: Vec<String> = list
                            .iter()
                            .filter_map(|e| e.as_str().map(str::to_string))
                            .collect();
                        if !msgs.is_empty() {
                            parts.push(format!("{field}: {}", msgs.join(", ")));
                        }
                    }
                    serde_json::Value::String(s) => parts.push(format!("{field}: {s}")),
                    _ => {}
                }
            }
            if !parts.is_empty() {
                line = format!("{line} ({})", parts.join("; "));
            }
        }
        return line;
    }

    let snippet: String = body.chars().take(160).collect();
    if snippet.trim().is_empty() {
        format!("{} {fallback}", status.as_u16())
    } else {
        format!("{status}: {snippet}")
    }
}

// ── Backend trait adapter ──────────────────────────────────────────────────
// Implements the modular backend abstraction so app/UI code can target
// `backend::Backend` while this file remains the canonical REST v1 adapter.

impl crate::backend::LiveBackend for ApiClient {
    fn open_event_stream<'a>(
        &'a self,
        path: &'a str,
    ) -> crate::backend::BackendFuture<'a, crate::backend::EventStream> {
        Box::pin(self.open_stream(path))
    }
}

impl crate::backend::SessionBackend for ApiClient {
    fn backend_url(&self) -> &str {
        ApiClient::backend_url(self)
    }
    fn session_active(&self) -> bool {
        ApiClient::session_active(self)
    }
    fn export_session(&self) -> Option<String> {
        ApiClient::export_session(self)
    }
    fn import_session(&self, raw: &str) -> anyhow::Result<()> {
        ApiClient::import_session(self, raw)
    }
    fn login<'a>(
        &'a self,
        email: &'a str,
        password: &'a str,
    ) -> crate::backend::BackendFuture<'a, crate::models::User> {
        Box::pin(async move { ApiClient::login(self, email, password).await })
    }
    fn login_with_totp<'a>(
        &'a self,
        email: &'a str,
        password: &'a str,
        totp: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, crate::models::User> {
        Box::pin(async move { ApiClient::login_with_totp(self, email, password, totp).await })
    }
    fn register<'a>(
        &'a self,
        email: &'a str,
        password: &'a str,
        full_name: &'a str,
    ) -> crate::backend::BackendFuture<'a, crate::models::User> {
        Box::pin(async move { ApiClient::register(self, email, password, full_name).await })
    }
    fn logout<'a>(&'a self) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::logout(self).await })
    }
    fn me(&self) -> crate::backend::BackendFuture<'_, crate::models::User> {
        Box::pin(async move { ApiClient::me(self).await })
    }
    fn anonymous<'a>(
        &'a self,
        device_name: &'a str,
    ) -> crate::backend::BackendFuture<'a, (crate::models::User, String)> {
        Box::pin(async move { ApiClient::anonymous(self, device_name).await })
    }
    fn recover_account<'a>(
        &'a self,
        code: &'a str,
    ) -> crate::backend::BackendFuture<'a, (crate::models::User, String)> {
        Box::pin(async move { ApiClient::recover_account(self, code).await })
    }
    fn list_sessions(&self) -> crate::backend::BackendFuture<'_, Vec<crate::models::SessionInfo>> {
        Box::pin(async move { ApiClient::list_sessions(self).await })
    }
    fn revoke_session<'a>(&'a self, id: &'a str) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::revoke_session(self, id).await })
    }
    fn logout_all(&self) -> crate::backend::BackendFuture<'_, ()> {
        Box::pin(async move { ApiClient::logout_all(self).await })
    }
    fn change_password<'a>(
        &'a self,
        current_password: Option<&'a str>,
        new_password: &'a str,
        confirm_password: &'a str,
    ) -> crate::backend::BackendFuture<'a, bool> {
        Box::pin(async move {
            ApiClient::change_password(self, current_password, new_password, confirm_password).await
        })
    }
    fn delete_my_account<'a>(
        &'a self,
        confirm: &'a str,
        current_password: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::delete_my_account(self, confirm, current_password).await })
    }
}

impl crate::backend::DiagnosticsBackend for ApiClient {
    fn submit_diagnostic<'a>(
        &'a self,
        category: &'a str,
        message: &'a str,
        platform: &'a str,
    ) -> crate::backend::BackendFuture<'a, i64> {
        Box::pin(
            async move { ApiClient::submit_diagnostic(self, category, message, platform).await },
        )
    }
}

impl crate::backend::MfaBackend for ApiClient {
    fn mfa_enroll<'a>(
        &'a self,
        password: &'a str,
    ) -> crate::backend::BackendFuture<'a, (String, String)> {
        Box::pin(async move { ApiClient::mfa_enroll(self, password).await })
    }
    fn mfa_verify<'a>(&'a self, code: &'a str) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::mfa_verify(self, code).await })
    }
    fn mfa_status<'a>(&'a self) -> crate::backend::BackendFuture<'a, bool> {
        Box::pin(async move { ApiClient::mfa_status(self).await })
    }
    fn mfa_disable<'a>(&'a self, code: &'a str) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::mfa_disable(self, code).await })
    }
}

impl crate::backend::EmailBackend for ApiClient {
    fn email_change_status(
        &self,
    ) -> crate::backend::BackendFuture<'_, Option<crate::models::EmailChange>> {
        Box::pin(async move { ApiClient::email_change_status(self).await })
    }
    fn request_email_change<'a>(
        &'a self,
        new_email: &'a str,
        current_password: &'a str,
        totp: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, i64> {
        Box::pin(async move {
            ApiClient::request_email_change(self, new_email, current_password, totp).await
        })
    }
    fn confirm_email_change<'a>(&'a self, code: &'a str) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::confirm_email_change(self, code).await })
    }
    fn cancel_email_change(&self) -> crate::backend::BackendFuture<'_, ()> {
        Box::pin(async move { ApiClient::cancel_email_change(self).await })
    }
}

impl crate::backend::MessagingBackend for ApiClient {
    fn publish_message_key<'a>(
        &'a self,
        bundle: &'a MessagePublicBundle,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::publish_message_key(self, bundle).await })
    }
    fn get_message_key<'a>(
        &'a self,
        user_id: i64,
    ) -> crate::backend::BackendFuture<'a, Option<MessagePublicBundle>> {
        Box::pin(async move { ApiClient::get_message_key(self, user_id).await })
    }
    fn send_message<'a>(
        &'a self,
        recipient_id: i64,
        sealed: &'a SealedMessage,
    ) -> crate::backend::BackendFuture<'a, Message> {
        Box::pin(async move { ApiClient::send_message(self, recipient_id, sealed).await })
    }
    fn message_thread<'a>(
        &'a self,
        friend_id: i64,
        before_id: Option<i64>,
        limit: usize,
    ) -> crate::backend::BackendFuture<'a, MessageThread> {
        Box::pin(async move { ApiClient::message_thread(self, friend_id, before_id, limit).await })
    }
    fn message_conversations<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<MessageConversation>> {
        Box::pin(async move { ApiClient::message_conversations(self).await })
    }
    fn mark_messages_read<'a>(&'a self, friend_id: i64) -> crate::backend::BackendFuture<'a, i64> {
        Box::pin(async move { ApiClient::mark_messages_read(self, friend_id).await })
    }
    fn unread_messages<'a>(&'a self) -> crate::backend::BackendFuture<'a, i64> {
        Box::pin(async move { ApiClient::unread_messages(self).await })
    }
}

impl crate::backend::FriendsBackend for ApiClient {
    fn get_friendships<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::Friendship>> {
        Box::pin(async move { ApiClient::get_friendships(self).await })
    }
    fn send_friend_request<'a>(&'a self, email: &'a str) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::send_friend_request(self, email).await })
    }
    fn respond_to_friendship<'a>(
        &'a self,
        id: i64,
        action: &'a str,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::respond_to_friendship(self, id, action).await })
    }
    fn delete_friendship<'a>(&'a self, id: i64) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::delete_friendship(self, id).await })
    }
}

impl crate::backend::LocationBackend for ApiClient {
    fn get_location_shares<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::LocationShare>> {
        Box::pin(async move { ApiClient::get_location_shares(self).await })
    }
    fn create_location_share<'a>(
        &'a self,
        friendship_id: i64,
        direction: &'a str,
        precision_level: &'a str,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move {
            ApiClient::create_location_share(self, friendship_id, direction, precision_level).await
        })
    }
    fn create_share_with_expiry<'a>(
        &'a self,
        friendship_id: i64,
        direction: &'a str,
        precision_level: &'a str,
        duration_hours: Option<i64>,
        label: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move {
            ApiClient::create_share_with_expiry(
                self,
                friendship_id,
                direction,
                precision_level,
                duration_hours,
                label,
            )
            .await
        })
    }
    fn update_location_share<'a>(
        &'a self,
        share_id: i64,
        is_active: Option<bool>,
        precision: Option<String>,
        duration_hours: Option<i64>,
        label: Option<String>,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move {
            ApiClient::update_location_share(
                self,
                share_id,
                is_active,
                precision,
                duration_hours,
                label,
            )
            .await
        })
    }
    fn delete_share<'a>(&'a self, share_id: i64) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::delete_share(self, share_id).await })
    }
    fn get_friend_locations<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::FriendLocation>> {
        Box::pin(async move { ApiClient::get_friend_locations(self).await })
    }
    fn publish_location<'a>(
        &'a self,
        latitude: f64,
        longitude: f64,
        accuracy: f64,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(
            async move { ApiClient::publish_location(self, latitude, longitude, accuracy).await },
        )
    }
    fn get_my_location<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, crate::models::FriendLocation> {
        Box::pin(async move { ApiClient::get_my_location(self).await })
    }
    fn get_location_history(
        &self,
    ) -> crate::backend::BackendFuture<'_, Vec<crate::models::LocationPoint>> {
        Box::pin(async move { ApiClient::get_location_history(self).await })
    }
    fn get_place_notes(&self) -> crate::backend::BackendFuture<'_, Vec<crate::models::PlaceNote>> {
        Box::pin(async move { ApiClient::get_place_notes(self).await })
    }
    fn create_place_note<'a>(
        &'a self,
        latitude: f64,
        longitude: f64,
        label: &'a str,
        message: &'a str,
        photo: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, crate::models::PlaceNote> {
        Box::pin(async move {
            ApiClient::create_place_note(self, latitude, longitude, label, message, photo).await
        })
    }
    fn delete_place_note<'a>(&'a self, id: i64) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::delete_place_note(self, id).await })
    }
    fn create_check_in<'a>(
        &'a self,
        lat: f64,
        lon: f64,
        note: &'a str,
        kind: &'a str,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::create_check_in(self, lat, lon, note, kind).await })
    }
    fn list_check_ins<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::CheckIn>> {
        Box::pin(async move { ApiClient::list_check_ins(self).await })
    }
    fn trigger_emergency<'a>(
        &'a self,
        lat: f64,
        lon: f64,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::trigger_emergency(self, lat, lon).await })
    }
    fn list_emergencies<'a>(
        &'a self,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::EmergencyAlert>> {
        Box::pin(async move { ApiClient::list_emergencies(self).await })
    }
}

impl crate::backend::MapBackend for ApiClient {
    fn map_capabilities(&self) -> crate::backend::BackendFuture<'_, crate::osm::MapCapabilities> {
        Box::pin(async move { ApiClient::map_capabilities(self).await })
    }
    fn map_search<'a>(
        &'a self,
        q: &'a str,
        lat: Option<f64>,
        lon: Option<f64>,
        limit: usize,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::osm::SearchPlace>> {
        Box::pin(async move { ApiClient::map_search(self, q, lat, lon, limit).await })
    }
    fn map_reverse(
        &self,
        lat: f64,
        lon: f64,
    ) -> crate::backend::BackendFuture<'_, crate::osm::SearchPlace> {
        Box::pin(async move { ApiClient::map_reverse(self, lat, lon).await })
    }
    fn map_route<'a>(
        &'a self,
        from: (f64, f64),
        to: (f64, f64),
        mode: &'a str,
        via: &'a [(f64, f64)],
        avoid: &'a [String],
        alternatives: bool,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::osm::Route>> {
        Box::pin(async move {
            ApiClient::map_route(self, from, to, mode, via, avoid, alternatives).await
        })
    }
}

impl crate::backend::UsersBackend for ApiClient {
    fn list_users<'a>(&'a self) -> crate::backend::BackendFuture<'a, Vec<crate::models::User>> {
        Box::pin(async move { ApiClient::list_users(self).await })
    }
    fn search_users<'a>(
        &'a self,
        q: &'a str,
    ) -> crate::backend::BackendFuture<'a, Vec<crate::models::User>> {
        Box::pin(async move { ApiClient::search_users(self, q).await })
    }
    fn update_user<'a>(
        &'a self,
        id: i64,
        body: serde_json::Value,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::update_user(self, id, body).await })
    }
    fn delete_user<'a>(&'a self, id: i64) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::delete_user(self, id).await })
    }
}

impl crate::backend::AdminBackend for ApiClient {
    fn admin_overview(&self) -> crate::backend::BackendFuture<'_, serde_json::Value> {
        Box::pin(async move { ApiClient::admin_overview(self).await })
    }
    fn admin_users(&self) -> crate::backend::BackendFuture<'_, Vec<serde_json::Value>> {
        Box::pin(async move { ApiClient::admin_users(self).await })
    }
    fn admin_create_user<'a>(
        &'a self,
        email: &'a str,
        full_name: &'a str,
        role: &'a str,
        password: &'a str,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move {
            ApiClient::admin_create_user(self, email, full_name, role, password).await
        })
    }
    fn admin_update_user<'a>(
        &'a self,
        id: i64,
        body: serde_json::Value,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::admin_update_user(self, id, body).await })
    }
    fn admin_delete_user<'a>(&'a self, id: i64) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::admin_delete_user(self, id).await })
    }
    fn admin_reset_password<'a>(
        &'a self,
        id: i64,
        password: &'a str,
        reset_mfa: bool,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(
            async move { ApiClient::admin_reset_password(self, id, password, reset_mfa).await },
        )
    }
    fn admin_diagnostics<'a>(
        &'a self,
        status: Option<&'a str>,
    ) -> crate::backend::BackendFuture<'a, (Vec<crate::models::DiagnosticReport>, i64, i64)> {
        Box::pin(async move { ApiClient::admin_diagnostics(self, status).await })
    }
    fn admin_update_report<'a>(
        &'a self,
        id: i64,
        status: &'a str,
    ) -> crate::backend::BackendFuture<'a, ()> {
        Box::pin(async move { ApiClient::admin_update_report(self, id, status).await })
    }
    fn admin_audit(
        &self,
    ) -> crate::backend::BackendFuture<'_, Vec<crate::models::AdminAuditEntry>> {
        Box::pin(async move { ApiClient::admin_audit(self).await })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        email_change_body, login_body, map_route_path, parse_email_change_status,
        update_share_body, validate_backend_url_with_allowlist, SessionSnapshot,
    };
    use crate::models::EmailChange;

    #[test]
    fn the_email_request_sends_the_code_only_when_one_was_typed() {
        assert_eq!(
            email_change_body("new@example.org", "pw", None),
            serde_json::json!({ "new_email": "new@example.org", "current_password": "pw" })
        );
        assert_eq!(
            email_change_body("new@example.org", "pw", Some(" 123456 "))["totp_code"],
            "123456"
        );
        assert!(
            email_change_body("new@example.org", "pw", Some("  "))
                .get("totp_code")
                .is_none(),
            "a blank code is not sent"
        );
    }

    #[test]
    fn a_waiting_email_change_is_read_only_when_it_has_an_address() {
        assert_eq!(
            parse_email_change_status(&serde_json::json!({ "pending": false })),
            None
        );
        assert_eq!(
            parse_email_change_status(&serde_json::json!({
                "pending": true,
                "new_email": "new@example.org",
                "expires_in_seconds": 600,
            })),
            Some(EmailChange {
                new_email: "new@example.org".to_string(),
                expires_in_seconds: 600,
            })
        );
        assert_eq!(
            parse_email_change_status(&serde_json::json!({ "pending": true })),
            None,
            "a change with no address is not shown"
        );
    }

    #[test]
    fn accepts_loopback_http_development_urls() {
        for url in [
            "http://localhost:8000",
            "http://127.0.0.1:8000",
            "http://[::1]:8000",
            "http://LOCALHOST:8000",
        ] {
            assert!(
                validate_backend_url_with_allowlist(url, &[]).is_ok(),
                "{url} should be accepted"
            );
        }
    }

    #[test]
    fn accepts_https_everywhere() {
        for url in ["https://api.example.com", "https://10.0.0.5:8443"] {
            assert!(
                validate_backend_url_with_allowlist(url, &[]).is_ok(),
                "{url} should be accepted"
            );
        }
    }

    // Internal container DNS is an explicit, exact-host opt-in — never a
    // wildcard and never the default.
    #[test]
    fn accepts_explicitly_allowed_plaintext_internal_host() {
        let allowed = vec!["gateway".to_string()];
        assert!(validate_backend_url_with_allowlist("http://gateway", &allowed).is_ok());
        assert!(validate_backend_url_with_allowlist("http://GATEWAY:8000", &allowed).is_ok());
        assert!(
            validate_backend_url_with_allowlist("http://db:5432", &allowed).is_err(),
            "only the listed host may use plaintext"
        );
    }

    // Fail closed: non-loopback plain HTTP is the exact regression this
    // policy exists to prevent (ADR-0006).
    #[test]
    fn rejects_plaintext_http_to_non_loopback_hosts() {
        for url in [
            "http://example.com",
            "http://api.example.com:8000",
            "http://192.168.1.10:8000",
            "http://10.0.2.2:8000",
        ] {
            assert!(
                validate_backend_url_with_allowlist(url, &[]).is_err(),
                "{url} must be rejected"
            );
        }
    }

    #[test]
    fn rejects_unsupported_schemes_and_garbage() {
        for url in ["ftp://example.com", "ws://localhost:8000", "not a url", ""] {
            assert!(
                validate_backend_url_with_allowlist(url, &[]).is_err(),
                "{url} must be rejected"
            );
        }
    }

    #[test]
    fn search_place_deserializes_distance() {
        let value = serde_json::json!({
            "display_name": "Cafe",
            "short_name": "Cafe",
            "latitude": 47.0,
            "longitude": 28.8,
            "category": "cafe",
            "place_type": "cafe",
            "distance_m": 12.5
        });
        let place: crate::osm::SearchPlace = serde_json::from_value(value).unwrap();
        assert_eq!(place.distance_m, Some(12.5));
    }

    #[test]
    fn route_deserializes_points_and_steps() {
        let value = serde_json::json!({
            "distance_m": 4200.0,
            "duration_s": 540.0,
            "summary": "Main",
            "points": [[47.0, 28.8], [47.1, 28.9]],
            "steps": [{"text": "Turn right", "distance_m": 120.0, "duration_s": 18.0}],
            "legs": [{"distance_m": 4200.0, "duration_s": 540.0}]
        });
        let route: crate::osm::Route = serde_json::from_value(value).unwrap();
        assert_eq!(route.points.len(), 2);
        assert_eq!(route.steps[0].distance_m, Some(120.0));
    }

    #[test]
    fn session_snapshot_round_trips_without_identity_fields() {
        let snapshot = SessionSnapshot {
            cookies: vec!["session_id=abc".into()],
            csrf_token: Some("csrf".into()),
        };
        let json = snapshot.to_json();
        assert!(json.contains("session_id=abc"));
        assert!(!json.contains("password"));
        assert!(!json.contains("email"));
        let back = SessionSnapshot::from_json(&json).unwrap();
        assert_eq!(back, snapshot);
    }

    #[test]
    fn session_info_deserializes_current_flag() {
        let value = serde_json::json!({
            "id": "abcd1234",
            "current": true,
            "auth_method": "email",
            "mfa_pending": false,
            "created_at": "2026-11-14T00:00:00Z",
            "last_activity": "2026-11-14T00:00:00Z"
        });
        let session: crate::models::SessionInfo = serde_json::from_value(value).unwrap();
        assert!(session.current);
        assert_eq!(session.id, "abcd1234");
    }

    #[test]
    fn update_share_body_includes_duration_and_precision() {
        let body = update_share_body(Some(false), Some("city_only"), Some(24), Some("Work trip"));
        assert_eq!(body["is_active"], false);
        assert_eq!(body["precision_level"], "city_only");
        assert_eq!(body["duration_hours"], 24);
        assert_eq!(body["label"], "Work trip");
        let unchanged = update_share_body(None, None, None, None);
        assert!(unchanged.as_object().unwrap().is_empty());
    }

    #[test]
    fn login_body_includes_totp_only_when_present() {
        let with = login_body("a@b.c", "pw", Some("123456"));
        assert_eq!(with["totp"], "123456");
        let without = login_body("a@b.c", "pw", None);
        assert!(without.get("totp").is_none());
        assert!(without.get("password").is_some());
    }

    #[test]
    fn map_route_path_encodes_via_avoid_and_mode() {
        let path = map_route_path(
            (47.0, 28.8),
            (47.1, 28.9),
            "foot",
            &[(47.05, 28.85)],
            &["toll".to_string(), "ferry".to_string()],
            true,
        );
        assert!(path.starts_with("/map/route?"));
        assert!(path.contains("from_lat=47.000000"));
        assert!(path.contains("mode=foot"));
        assert!(path.contains("via=47.050000,28.850000"));
        assert!(path.contains("avoid=toll,ferry"));
        assert!(path.contains("alternatives=true"));
        assert!(!path.contains("email"));
    }
}
