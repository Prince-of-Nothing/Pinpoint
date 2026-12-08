//! Friendships domain: `pinpoint_friendships` load / persist.
//!
//! Owner: Users (`ServiceKind::owns_friendships`).

use super::{AppState, Store};
use crate::models::Friendship;

/// What removing a friendship found. Only `Removed` changed anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendshipRemoval {
    /// The friendship and its shares are gone from the database and this replica.
    Removed,
    /// No friendship with that id involves the caller.
    NotFound,
    /// The database could not remove them; nothing changed.
    Unavailable,
}

impl AppState {
    pub(super) async fn load_friendships(&self, store: &mut Store) {
        let Some(pool) = &self.pg else { return };
        let rows: Vec<(
            i64,
            i64,
            i64,
            Option<String>,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
        )> = sqlx::query_as(
            "SELECT id, requester_id, receiver_id, requester_name, receiver_name, status, created_at, responded_at FROM pinpoint_friendships ORDER BY id",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default();
        for (id, requester_id, receiver_id, rn, dn, status, created_at, responded_at) in rows {
            store.next_friendship_id = store.next_friendship_id.max(id + 1);
            store.friendships.push(Friendship {
                id,
                requester_id,
                receiver_id,
                requester_name: rn.unwrap_or_default(),
                receiver_name: dn.unwrap_or_default(),
                status,
                created_at,
                responded_at,
            });
        }
    }

    pub(super) async fn persist_friendships(
        &self,
        _tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        _store: &Store,
    ) {
        // Friendships are written by sql_upsert_friendship/sql_delete_friendship
        // only. A whole-store snapshot would resurrect a removed friendship
        // (or a request another replica just accepted) after the explicit write.
    }

    /// Write one friendship row. Returns `false` when the row could not be saved, so
    /// the caller can leave memory as it was. In-memory mode reports success.
    pub async fn sql_upsert_friendship(&self, f: &Friendship) -> bool {
        let Some(pool) = &self.pg else { return true };
        if let Err(error) = sqlx::query("INSERT INTO pinpoint_friendships (id, requester_id, receiver_id, requester_name, receiver_name, status, created_at, responded_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO UPDATE SET requester_id = EXCLUDED.requester_id, receiver_id = EXCLUDED.receiver_id, requester_name = EXCLUDED.requester_name, receiver_name = EXCLUDED.receiver_name, status = EXCLUDED.status, created_at = EXCLUDED.created_at, responded_at = EXCLUDED.responded_at")
            .bind(f.id)
            .bind(f.requester_id)
            .bind(f.receiver_id)
            .bind(&f.requester_name)
            .bind(&f.receiver_name)
            .bind(&f.status)
            .bind(&f.created_at)
            .bind(&f.responded_at)
            .execute(pool)
            .await
        {
            tracing::error!(%error, "could not save a friendship in PostgreSQL");
            return false;
        }
        true
    }

    /// Remove a friendship and every share attached to it in one transaction. The shares
    /// go first, so a role that may not delete shares fails the whole removal and the
    /// friendship stays. Errors are returned, never swallowed.
    pub async fn sql_delete_friendship(&self, id: i64) -> Result<(), sqlx::Error> {
        let Some(pool) = &self.pg else { return Ok(()) };
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM pinpoint_shares WHERE friendship_id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM pinpoint_friendships WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await
    }

    /// Unfriend. The caller must be one of the two people in the friendship. The database
    /// is written first; this replica's copy changes only once it has been.
    pub async fn remove_friendship(&self, id: i64, user_id: i64) -> FriendshipRemoval {
        let involved = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .friendships
            .iter()
            .any(|f| f.id == id && (f.requester_id == user_id || f.receiver_id == user_id));
        if !involved {
            return FriendshipRemoval::NotFound;
        }
        if let Err(error) = self.sql_delete_friendship(id).await {
            tracing::error!(%error, friendship = id, "friendship removal could not be saved");
            return FriendshipRemoval::Unavailable;
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.friendships.retain(|f| f.id != id);
        store.shares.retain(|s| s.friendship_id != id);
        FriendshipRemoval::Removed
    }
}
