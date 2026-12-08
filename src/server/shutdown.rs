//! Stop signal for the HTTP services.
//!
//! Every service passes [`shutdown_signal`] to `axum::serve(..).with_graceful_shutdown(..)`.
//! The listener stops accepting connections when it resolves, and requests already in
//! flight are allowed to finish. Ctrl-C works everywhere; SIGTERM is also handled on
//! Unix, which is the signal an orchestrator or `docker stop` sends first.

/// Resolves when the process is asked to stop: on Ctrl-C, or on SIGTERM on Unix.
pub async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "could not listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "could not listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutdown requested: finishing requests already in flight");
}
