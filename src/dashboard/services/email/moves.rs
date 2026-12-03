// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: verified moves of one message or a batch.

use super::*;

impl EmailService {
    /// Move one message and confirm it left the source and arrived in the destination.
    /// Returns whether the destination copy was positively identified.
    async fn verified_move(
        client: &AccountImapClient,
        uid: u32,
        from_folder: &str,
        to_folder: &str,
    ) -> Result<bool, ImapError> {
        let session = client.session_arc();
        let verifier = MoveVerifier::new(session.clone());
        let pending = verifier.prepare(uid, from_folder, to_folder).await?;
        crate::imap::atomic::AtomicImapOperations::new((*session).clone())
            .atomic_move(uid, from_folder, to_folder)
            .await?;
        verifier.confirm(&pending, from_folder, to_folder).await
    }

    /// Atomically move a single email between folders of the given account.
    /// Returns whether the destination copy was positively identified.
    pub async fn atomic_move_message_for_account(
        &self,
        uid: u32,
        from_folder: &str,
        to_folder: &str,
        account_id: &str,
    ) -> Result<bool, EmailServiceError> {
        debug!(
            "Atomically moving email {} from {} to {} for account {}",
            uid, from_folder, to_folder, account_id
        );

        let account = self.get_account(account_id).await?;
        let client = self
            .create_session_with_status(&account, account_id, "move")
            .await?;
        let result = Self::verified_move(&client, uid, from_folder, to_folder).await;
        Self::logout_session(&client).await;
        let destination_verified = result?;
        self.forget_cached(&account.email_address, from_folder, &[uid])
            .await;

        info!(
            "Successfully moved email {} from {} to {} for account {}",
            uid, from_folder, to_folder, account_id
        );
        Ok(destination_verified)
    }

    /// Move multiple emails between folders of the given account. Returns the UIDs whose
    /// destination copy could not be positively identified; fails if any UID failed to move.
    pub async fn atomic_batch_move_for_account(
        &self,
        uids: &[u32],
        from_folder: &str,
        to_folder: &str,
        account_id: &str,
    ) -> Result<Vec<u32>, EmailServiceError> {
        debug!(
            "Atomically moving {} emails from {} to {} for account {}",
            uids.len(),
            from_folder,
            to_folder,
            account_id
        );

        let account = self.get_account(account_id).await?;
        let client = self
            .create_session_with_status(&account, account_id, "batch move")
            .await?;

        let mut moved = Vec::new();
        let mut unverified = Vec::new();
        let mut failures = Vec::new();
        for &uid in uids {
            match Self::verified_move(&client, uid, from_folder, to_folder).await {
                Ok(destination_verified) => {
                    moved.push(uid);
                    if !destination_verified {
                        unverified.push(uid);
                    }
                }
                Err(e) => failures.push(format!("{}: {}", uid, e)),
            }
        }
        Self::logout_session(&client).await;
        self.forget_cached(&account.email_address, from_folder, &moved)
            .await;

        if !failures.is_empty() {
            return Err(ImapError::Other(format!(
                "Moved UIDs {:?}; failed UIDs: {}",
                moved,
                failures.join("; ")
            ))
            .into());
        }

        // Note: Cache will be invalidated naturally on next access
        info!(
            "Successfully moved {} emails from {} to {} for account {}",
            uids.len(),
            from_folder,
            to_folder,
            account_id
        );
        Ok(unverified)
    }
}
