//! Check-ins and emergency alerts (ADR 0034).
//!
//! Each is written to the database by the operation that creates or changes it, with an id
//! from a database sequence. A write the database refuses is returned to the caller, so
//! nobody is told an alert was saved when it was not. Without Postgres the store in memory
//! is the only copy.

use super::AppState;
use crate::models::{CheckIn, EmergencyAlert};

/// Why a change to a check-in or an alert did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncidentChange {
    /// Nothing with that id belongs to the caller.
    NotFound,
    /// The database did not take the change.
    Unavailable,
}

impl AppState {
    /// Save a new check-in and return it with its id. The `id` passed in is ignored.
    /// `None` when it could not be saved.
    pub async fn record_check_in(&self, mut check_in: CheckIn) -> Option<CheckIn> {
        if let Some(pool) = &self.pg {
            let saved = sqlx::query_scalar::<_, i64>(
                "INSERT INTO pinpoint_checkins (id, user_id, user_name, latitude, longitude, note, kind, created_at) VALUES (nextval('pinpoint_checkin_id_seq'),$1,$2,$3,$4,$5,$6,$7) RETURNING id",
            )
            .bind(check_in.user_id)
            .bind(&check_in.user_name)
            .bind(check_in.latitude)
            .bind(check_in.longitude)
            .bind(&check_in.note)
            .bind(&check_in.kind)
            .bind(&check_in.created_at)
            .fetch_one(pool)
            .await;
            match saved {
                Ok(id) => check_in.id = id,
                Err(error) => {
                    tracing::error!(%error, "a check-in could not be saved");
                    return None;
                }
            }
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.pg.is_none() {
            check_in.id = store.next_check_in_id;
            store.next_check_in_id += 1;
        }
        // A reload may already have brought the new row in.
        store.check_ins.retain(|c| c.id != check_in.id);
        store.check_ins.push(check_in.clone());
        Some(check_in)
    }

    /// Save a new emergency alert and return it with its id. The `id` passed in is
    /// ignored. `None` when it could not be saved.
    pub async fn record_emergency(&self, mut alert: EmergencyAlert) -> Option<EmergencyAlert> {
        if let Some(pool) = &self.pg {
            let saved = sqlx::query_scalar::<_, i64>(
                "INSERT INTO pinpoint_emergencies (id, user_id, user_name, latitude, longitude, created_at, resolved) VALUES (nextval('pinpoint_emergency_id_seq'),$1,$2,$3,$4,$5,$6) RETURNING id",
            )
            .bind(alert.user_id)
            .bind(&alert.user_name)
            .bind(alert.latitude)
            .bind(alert.longitude)
            .bind(&alert.created_at)
            .bind(alert.resolved)
            .fetch_one(pool)
            .await;
            match saved {
                Ok(id) => alert.id = id,
                Err(error) => {
                    tracing::error!(%error, "an emergency alert could not be saved");
                    return None;
                }
            }
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.pg.is_none() {
            alert.id = store.next_emergency_id;
            store.next_emergency_id += 1;
        }
        store.emergencies.retain(|e| e.id != alert.id);
        store.emergencies.push(alert.clone());
        Some(alert)
    }

    /// Resolve or re-open one of `user_id`'s own alerts.
    pub async fn set_emergency_resolved(
        &self,
        id: i64,
        user_id: i64,
        resolved: bool,
    ) -> Result<EmergencyAlert, IncidentChange> {
        let mine = |e: &&mut EmergencyAlert| e.id == id && e.user_id == user_id;
        let known = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .emergencies
            .iter_mut()
            .find(mine)
            .is_some();
        if !known {
            return Err(IncidentChange::NotFound);
        }
        if let Some(pool) = &self.pg {
            let changed = sqlx::query(
                "UPDATE pinpoint_emergencies SET resolved=$1 WHERE id=$2 AND user_id=$3",
            )
            .bind(resolved)
            .bind(id)
            .bind(user_id)
            .execute(pool)
            .await;
            match changed {
                Ok(result) if result.rows_affected() > 0 => {}
                Ok(_) => return Err(IncidentChange::NotFound),
                Err(error) => {
                    tracing::error!(%error, "an emergency alert could not be changed");
                    return Err(IncidentChange::Unavailable);
                }
            }
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let alert = store
            .emergencies
            .iter_mut()
            .find(mine)
            .ok_or(IncidentChange::NotFound)?;
        alert.resolved = resolved;
        Ok(alert.clone())
    }

    /// Delete one of the caller's own check-ins. The database goes first, so this
    /// replica's copy changes only once the row is really gone.
    pub async fn delete_check_in(&self, id: i64, user_id: i64) -> Result<(), IncidentChange> {
        let known = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .check_ins
            .iter()
            .any(|c| c.id == id && c.user_id == user_id);
        if !known {
            return Err(IncidentChange::NotFound);
        }
        if let Some(pool) = &self.pg {
            let deleted = sqlx::query("DELETE FROM pinpoint_checkins WHERE id=$1 AND user_id=$2")
                .bind(id)
                .bind(user_id)
                .execute(pool)
                .await;
            match deleted {
                Ok(result) if result.rows_affected() > 0 => {}
                Ok(_) => return Err(IncidentChange::NotFound),
                Err(error) => {
                    tracing::error!(%error, "a check-in could not be deleted");
                    return Err(IncidentChange::Unavailable);
                }
            }
        }
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .check_ins
            .retain(|c| c.id != id);
        Ok(())
    }
}
