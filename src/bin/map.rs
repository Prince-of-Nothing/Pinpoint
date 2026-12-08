//! Map service binary (pure Rust).
//! Run: `cargo run --bin pinpoint-map` (BIND_ADDR default 0.0.0.0:8004).
use pinpoint_desktop::server::{
    guard, map_rate_limit, map_router, security_headers, status_routes, AppState, RequestLimits,
    ServiceKind,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    pinpoint_desktop::server::init_logs();
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8004".to_string());
    println!("pinpoint-map listening on http://{addr}/");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    let state = AppState::for_owner(ServiceKind::MapOnly);
    let rate_state = state.clone();
    let app = map_router().merge(status_routes()).with_state(state).layer(
        axum::middleware::from_fn_with_state(rate_state, map_rate_limit),
    );
    axum::serve(
        listener,
        guard(app, RequestLimits::default())
            .layer(axum::middleware::from_fn(security_headers))
            .into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(pinpoint_desktop::server::shutdown_signal())
    .await?;
    Ok(())
}
