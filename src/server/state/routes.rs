//! Routes a person is showing to friends: `pinpoint_routes`, one row per owner.
//!
//! Like the private trail, routes are read and written directly and are never part of
//! the shared snapshot. Without Postgres they live in [`Store::routes`]. ADR 0033.

use super::AppState;
use crate::models::SharedRoute;

/// A route and the instant it stops being shown, both as the owner last set them.
#[derive(Debug, Clone)]
pub struct StoredRoute {
    pub route: SharedRoute,
    pub expires_at: String,
}

impl StoredRoute {
    /// A route whose end cannot be read counts as over.
    fn live(&self) -> bool {
        chrono::DateTime::parse_from_rfc3339(&self.expires_at)
            .is_ok_and(|end| end.with_timezone(&chrono::Utc) > chrono::Utc::now())
    }
}

impl AppState {
    /// Keep `route` as its owner's current route, replacing any earlier one.
    /// `false` when the database could not save it.
    pub async fn set_route(&self, route: SharedRoute, expires_at: String) -> bool {
        let Some(pool) = &self.pg else {
            self.store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .routes
                .insert(route.user_id, StoredRoute { route, expires_at });
            return true;
        };
        let Ok(json) = serde_json::to_string(&route) else {
            return false;
        };
        let saved = sqlx::query("INSERT INTO pinpoint_routes (user_id, route, expires_at) VALUES ($1,$2,$3) ON CONFLICT (user_id) DO UPDATE SET route = EXCLUDED.route, expires_at = EXCLUDED.expires_at")
            .bind(route.user_id)
            .bind(json)
            .bind(expires_at)
            .execute(pool)
            .await;
        if let Err(error) = &saved {
            tracing::error!(%error, "a shared route could not be saved");
        }
        saved.is_ok()
    }

    /// Stop showing the owner's route. `false` when the database could not remove it,
    /// so the owner is never told a route stopped when it did not.
    pub async fn clear_route(&self, user_id: i64) -> bool {
        let Some(pool) = &self.pg else {
            self.store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .routes
                .remove(&user_id);
            return true;
        };
        let removed = sqlx::query("DELETE FROM pinpoint_routes WHERE user_id=$1")
            .bind(user_id)
            .execute(pool)
            .await;
        if let Err(error) = &removed {
            tracing::error!(%error, "a shared route could not be removed");
        }
        removed.is_ok()
    }

    /// The unexpired routes of `owners`. The caller decides who may be in that list.
    pub async fn routes_of(&self, owners: &[i64]) -> Vec<SharedRoute> {
        let Some(pool) = &self.pg else {
            let store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            return owners
                .iter()
                .filter_map(|owner| store.routes.get(owner))
                .filter(|stored| stored.live())
                .map(|stored| stored.route.clone())
                .collect();
        };
        let rows: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT user_id, route, expires_at FROM pinpoint_routes WHERE user_id = ANY($1)",
        )
        .bind(owners)
        .fetch_all(pool)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .filter_map(|(user_id, json, expires_at)| {
                let mut route: SharedRoute = serde_json::from_str(&json).ok()?;
                route.user_id = user_id;
                Some(StoredRoute { route, expires_at })
            })
            .filter(StoredRoute::live)
            .map(|stored| stored.route)
            .collect()
    }

    /// Delete routes past their end, so a forgotten one does not stay stored.
    pub async fn prune_routes(&self) {
        if let Some(pool) = &self.pg {
            // Every end is written by this service in one format, so text order is time order.
            if let Err(error) = sqlx::query("DELETE FROM pinpoint_routes WHERE expires_at < $1")
                .bind(chrono::Utc::now().to_rfc3339())
                .execute(pool)
                .await
            {
                tracing::error!(%error, "expired routes could not be removed");
            }
        }
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .routes
            .retain(|_, stored| stored.live());
    }
}
