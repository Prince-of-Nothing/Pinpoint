//! Action bodies for messages. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;
use std::sync::Mutex;

pub(super) async fn refresh_messages(app: &PinpointApp) {
    let _ = app.refresh_messages().await;
}

pub(super) async fn load_message_thread(app: &PinpointApp, friend_id: i64) {
    let _ = app.load_message_thread(friend_id).await;
}

pub(super) async fn send_message(
    app: &PinpointApp,
    restore_draft: &Mutex<Option<String>>,
    friend_id: i64,
    text: String,
) {
    if let Err(error) = app.send_message(friend_id, text.clone()).await {
        app.set_error(Some(format!("Could not send: {error}")));
        // The composer clears on submit; keep the text so a
        // transient failure does not lose the message.
        *restore_draft
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(text);
    }
}
