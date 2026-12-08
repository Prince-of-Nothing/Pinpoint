//! Pinpoint schema migrator (`pinpoint-migrate`).
//!
//! The only process that changes the database schema. It connects as the
//! `pinpoint_migrator` role, which owns every table, sequence and index, applies
//! the pending migrations, and exits. The services connect as their own roles,
//! which can only read and write data. They check the schema at boot and refuse
//! to start when it is behind.
//!
//! Run: `cargo run --bin pinpoint-migrate`
//! Env: `PINPOINT_MIGRATOR_DATABASE_URL` (required). Use the migrator role here,
//! not a service role. Setting only `DATABASE_URL` is refused on purpose.
//!
//! Exit status: 0 when every migration is recorded, 1 otherwise. The pending
//! versions are printed on failure.

use pinpoint_desktop::server::migrations::{apply_migrations, pending_migrations};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    pinpoint_desktop::server::init_logs();
    let Ok(url) = std::env::var("PINPOINT_MIGRATOR_DATABASE_URL") else {
        eprintln!("pinpoint-migrate: PINPOINT_MIGRATOR_DATABASE_URL is not set");
        std::process::exit(2);
    };
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .map_err(|error| {
            anyhow::anyhow!("pinpoint-migrate: cannot connect as the migrator: {error}")
        })?;

    let newly = apply_migrations(&pool).await;
    let pending = pending_migrations(&pool).await;
    if pending.is_empty() {
        println!(
            "pinpoint-migrate: schema is current ({} applied this run)",
            newly.len()
        );
        pool.close().await;
        return Ok(());
    }
    eprintln!(
        "pinpoint-migrate: {} migration(s) are still pending: {pending:?}. \
         Check the log above for the statement that failed.",
        pending.len()
    );
    pool.close().await;
    std::process::exit(1);
}
