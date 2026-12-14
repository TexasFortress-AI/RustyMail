// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: verified moves of one message or a batch.

use super::*;
use crate::imap::session::AsyncImapOps;

/// How many of a folder's newest mails are looked through for a moved message.
const NEWEST_MAILS_SEARCHED: usize = 500;

/// A Message-ID without the angle brackets and spaces around it.
fn bare_message_id(message_id: &str) -> &str {
    message_id
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
}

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

    /// Finds the message with `message_id` among the newest mails of `in_folder` and
    /// moves it to `to_folder`: how a move is taken back once the message has a new
    /// UID. Answers the UID it had in `in_folder`.
    pub async fn move_by_message_id_for_account(
        &self,
        message_id: &str,
        in_folder: &str,
        to_folder: &str,
        account_id: &str,
    ) -> Result<u32, EmailServiceError> {
        let account = self.get_account(account_id).await?;
        let client = self
            .create_session_with_status(&account, account_id, "move back")
            .await?;
        let result = Self::find_and_move(&client, message_id, in_folder, to_folder).await;
        Self::logout_session(&client).await;
        let uid = result?;
        self.forget_cached(&account.email_address, in_folder, &[uid])
            .await;
        info!(
            "Moved email {} back from {} to {} for account {}",
            uid, in_folder, to_folder, account_id
        );
        Ok(uid)
    }

    /// Message-IDs are compared here, not searched for on the server (see verified_move).
    async fn find_and_move(
        client: &AccountImapClient,
        message_id: &str,
        in_folder: &str,
        to_folder: &str,
    ) -> Result<u32, ImapError> {
        let session = client.session_arc();
        session.select_folder(in_folder).await?;
        let mut uids: Vec<u32> = session.search_emails("ALL").await?;
        uids.sort_unstable_by(|a, b| b.cmp(a));
        let wanted = bare_message_id(message_id);
        for uid in uids.into_iter().take(NEWEST_MAILS_SEARCHED) {
            let found = session.fetch_message_id(uid).await?;
            if found.as_deref().map(bare_message_id) == Some(wanted) {
                Self::verified_move(client, uid, in_folder, to_folder).await?;
                return Ok(uid);
            }
        }
        Err(ImapError::MissingData(format!(
            "The mail is not among the newest {} of {}",
            NEWEST_MAILS_SEARCHED, in_folder
        )))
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
