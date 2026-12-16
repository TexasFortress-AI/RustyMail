// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

impl AccountService {
    /// Called under the account-service mutex, or during startup before workers run.
    /// Only a removal explicitly recorded in the account file may be replayed.
    pub async fn delete_account(&self, email: &str) -> Result<(), AccountError> {
        let db = self.db()?;
        let _activity = crate::sqlite_pool::try_account_activity_lock(db).map_err(|e| {
            if e.kind() == std::io::ErrorKind::WouldBlock {
                AccountError::SyncBusy
            } else {
                AccountError::OperationFailed("Could not lock the local mail cache.".into())
            }
        })?;
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        if sqlx::query_scalar::<_, i64>("PRAGMA foreign_keys")
            .fetch_one(&mut *tx)
            .await?
            != 1
        {
            return Err(AccountError::OperationFailed(
                "Cache cleanup requires foreign keys.".into(),
            ));
        }

        let busy = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM outbox_queue WHERE account_email = ?1 AND status IN ('pending','sending'))
             OR EXISTS(SELECT 1 FROM background_jobs WHERE account_id = ?1 AND status = 'running')"
        ).bind(email).fetch_one(&mut *tx).await?;
        if busy {
            return Err(AccountError::WorkPending);
        }

        // These tables have no parent FK. The accounts cascade takes care of
        // folders, sync state, messages, attachment metadata and outbox rows.
        // The email delete trigger also clears both FTS and its indexing queue.
        for statement in [
            "DELETE FROM follow_ups WHERE account_id = ?",
            "DELETE FROM mail_decisions WHERE account_id = ?",
            "DELETE FROM folder_habits WHERE account_id = ?",
            "DELETE FROM triage_proposals WHERE account_id = ?",
            "DELETE FROM triage_watermarks WHERE account_id = ?",
            "DELETE FROM sync_backoff WHERE account_id = ?",
            "DELETE FROM background_jobs WHERE account_id = ?",
            "DELETE FROM accounts WHERE email_address = ?",
        ] {
            sqlx::query(statement).bind(email).execute(&mut *tx).await?;
        }

        // Until the atomic file replacement, any error rolls back the SQL and
        // leaves the account usable. After it, a crash on either side of commit
        // leaves a retry marker. Re-adding this address is blocked until cleared.
        self.account_store.begin_removal(email).await?;
        tx.commit().await?;
        self.connection_status_store.delete_status(email).await?;
        self.account_store.finish_removal(email).await?;
        Ok(())
    }
}
