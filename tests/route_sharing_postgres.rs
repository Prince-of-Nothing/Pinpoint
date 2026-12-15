//! Route sharing against a real Postgres: the switch is off on existing shares and survives a
//! reload, and routes are saved, expired, stopped and erased. Needs
//! `PINPOINT_TEST_PG_ADMIN_URL`; without it the test prints a skip line and passes.

use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::models::SharedRoute;
use pinpoint_desktop::server::{AppState, ServiceKind};
use sqlx::PgPool;
use url::Url;

#[tokio::test]
async fn routes_and_the_route_switch_are_kept_in_postgres() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!("pp_route_{}_{}", std::process::id(), nanos % 1_000_000_000);

    let admin = PgPool::connect(&admin_url).await.expect("admin connection");
    sqlx::query(&format!("CREATE DATABASE \"{database}\""))
        .execute(&admin)
        .await
        .expect("create the throwaway database");

    let mut test_url = Url::parse(&admin_url).expect("admin URL parses");
    test_url.set_path(&format!("/{database}"));
    // The schema is the migrator's job, and services refuse to start on an old schema.
    // This test is the superuser, so it plays the migrator and applies the schema first.
    let migrator = PgPool::connect(test_url.as_str())
        .await
        .expect("migrator connection to the throwaway database");
    pinpoint_desktop::server::migrations::apply_migrations(&migrator).await;
    migrator.close().await;
    // Set before the state is built: `from_env_for` reads these and checks the schema.
    std::env::set_var("DATABASE_URL", test_url.as_str());
    // 32 zero bytes in base64. A throwaway key for a throwaway database.
    std::env::set_var("DATA_ENCRYPTION_KEY", format!("{}=", "A".repeat(43)));

    let state = AppState::from_env_for(ServiceKind::All).await;
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("connection to the throwaway database");
    sqlx::query("INSERT INTO pinpoint_friendships (id, requester_id, receiver_id, status) VALUES (1, 2, 3, 'accepted')")
        .execute(&db)
        .await
        .expect("insert friendship");
    // A share written before the switch existed, as an upgraded database holds it.
    sqlx::query("INSERT INTO pinpoint_shares (id, friendship_id, owner_id, direction, precision_level, is_active) VALUES (10, 1, 2, 'to_friend', 'exact', true)")
        .execute(&db)
        .await
        .expect("insert share");
    state.refresh_from_db().await;
    let mut share = state.store.lock().expect("store lock").shares[0].clone();
    assert!(!share.share_route, "off for every existing share");

    share.share_route = true;
    state.sql_upsert_share(&share).await;
    state.refresh_from_db().await;
    assert!(
        state.store.lock().expect("store lock").shares[0].share_route,
        "the switch is saved and loaded"
    );

    let route = SharedRoute {
        user_id: 2,
        destination_name: "Station".into(),
        destination_lat: 47.02,
        destination_lon: 28.85,
        path: vec![(47.01, 28.86), (47.02, 28.85)],
        eta: chrono::Utc::now().to_rfc3339(),
    };
    let later = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    let earlier = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
    assert!(state.set_route(route.clone(), later.clone()).await);
    assert_eq!(state.routes_of(&[2, 3]).await, vec![route.clone()]);
    assert!(
        state.routes_of(&[3]).await.is_empty(),
        "only the owners asked for"
    );

    // Replacing with an ended route hides it, and the pruner deletes the row.
    assert!(state.set_route(route.clone(), earlier).await);
    assert!(
        state.routes_of(&[2]).await.is_empty(),
        "an ended route is not served"
    );
    state.prune_routes().await;
    let rows = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM pinpoint_routes")
            .fetch_one(&db)
            .await
            .expect("count routes")
    };
    assert_eq!(rows().await, 0);

    assert!(state.set_route(route.clone(), later.clone()).await);
    assert!(state.clear_route(2).await);
    assert_eq!(rows().await, 0, "stopping deletes the row");

    assert!(state.set_route(route, later).await);
    state.sql_delete_user(2).await;
    assert_eq!(rows().await, 0, "account deletion removes the route");

    drop(state);
    db.close().await;
    sqlx::query(&format!(
        "DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"
    ))
    .execute(&admin)
    .await
    .expect("drop the throwaway database");
    admin.close().await;
}
