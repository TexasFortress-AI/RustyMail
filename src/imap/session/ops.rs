// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AsyncImapOps for the real IMAP session: folders, search, fetch, flags, moves and appends.

use super::*;

#[async_trait]
impl AsyncImapOps for AsyncImapSessionWrapper {
    async fn login(&self, _username: &str, _password: &str) -> Result<(), ImapError> {
        Ok(())
    }

    async fn logout(&self) -> Result<(), ImapError> {
        info!("IMAP logout called - releasing session resources");
        let mut session_guard = self.session.lock().await;
        session_guard.logout().await.map_err(ImapError::from)?;
        info!("IMAP logout completed successfully");
        Ok(())
    }

    async fn list_folders(&self) -> Result<Vec<String>, ImapError> {
        let mut session_guard = self.session.lock().await;
        let mut folders_stream = session_guard
            .list(None, Some("*"))
            .await
            .map_err(ImapError::from)?;
        let mut folder_names = Vec::new();
        while let Some(folder_result) = folders_stream.try_next().await.map_err(ImapError::from)? {
            folder_names.push(folder_result.name().to_string());
        }
        Ok(folder_names)
    }

    async fn list_folders_hierarchical(
        &self,
    ) -> Result<Vec<crate::imap::types::Folder>, ImapError> {
        let mut session_guard = self.session.lock().await;
        let mut folders_stream = session_guard
            .list(None, Some("*"))
            .await
            .map_err(ImapError::from)?;
        let mut folder_data = Vec::new();
        while let Some(folder_result) = folders_stream.try_next().await.map_err(ImapError::from)? {
            let name = folder_result.name().to_string();
            let delimiter = folder_result.delimiter().map(|d| d.to_string());
            let attributes: Vec<String> = folder_result
                .attributes()
                .iter()
                .map(|attr| format!("{:?}", attr))
                .collect();
            folder_data.push((name, delimiter, attributes));
        }
        let hierarchy = crate::imap::types::Folder::build_hierarchy(folder_data);
        Ok(hierarchy)
    }

    /// Create and subscribe: mail clients such as Thunderbird only show
    /// subscribed folders. A failed SUBSCRIBE leaves the folder created.
    async fn create_folder(&self, name: &str) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        session_guard.create(name).await.map_err(ImapError::from)?;
        if let Err(e) = session_guard.subscribe(name).await {
            warn!(
                "Created folder {} but could not subscribe to it: {}",
                name, e
            );
        }
        Ok(())
    }

    async fn delete_folder(&self, name: &str) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        session_guard.delete(name).await.map_err(ImapError::from)
    }

    async fn rename_folder(&self, old_name: &str, new_name: &str) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        session_guard
            .rename(old_name, new_name)
            .await
            .map_err(ImapError::from)
    }

    async fn select_folder(&self, name: &str) -> Result<MailboxInfo, ImapError> {
        let mut session_guard = self.session.lock().await;
        let mailbox = session_guard.select(name).await.map_err(ImapError::from)?;
        let mut folder_guard = self.current_folder.lock().await;
        *folder_guard = Some(name.to_string());
        let mut info = MailboxInfo::from(mailbox);
        info.name = name.to_string();
        Ok(info)
    }

    async fn search_emails(&self, criteria: &str) -> Result<Vec<u32>, ImapError> {
        let mut session_guard = self.session.lock().await;
        let sequence_set = session_guard
            .uid_search(criteria)
            .await
            .map_err(ImapError::from)?;
        Ok(sequence_set.into_iter().collect())
    }

    async fn search_emails_structured(
        &self,
        criteria: &SearchCriteria,
    ) -> Result<Vec<u32>, ImapError> {
        let criteria_string = criteria.to_string();
        if criteria_string.trim().is_empty() {
            return Err(ImapError::InvalidCriteria(
                "Empty search criteria".to_string(),
            ));
        }
        debug!("Executing IMAP search with criteria: {}", criteria_string);
        let mut session_guard = self.session.lock().await;
        let sequence_set = session_guard
            .uid_search(&criteria_string)
            .await
            .map_err(|e| {
                error!(
                    "IMAP UID search failed for criteria '{}': {}",
                    criteria_string, e
                );
                ImapError::InvalidCriteria(format!("Search failed: {}", e))
            })?;
        let results: Vec<u32> = sequence_set.into_iter().collect();
        info!(
            "IMAP search returned {} results for criteria: {}",
            results.len(),
            criteria_string
        );
        Ok(results)
    }

    async fn fetch_emails(&self, uids: &[u32]) -> Result<Vec<Email>, ImapError> {
        async fn fetch_sequence(
            session: &Arc<TokioMutex<TlsImapSession>>,
            uids: &[u32],
        ) -> Result<Vec<Email>, ImapError> {
            let mut session_guard = session.lock().await;
            let sequence = uids
                .iter()
                .map(|uid| uid.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let mut fetch_stream = session_guard
                .uid_fetch(&sequence, "(UID INTERNALDATE BODY.PEEK[])")
                .await
                .map_err(ImapError::from)?;
            let mut emails = Vec::new();
            while let Some(fetch_result) = fetch_stream.try_next().await.map_err(ImapError::from)? {
                let email = Email::from_fetch(&fetch_result)?;
                debug!("Fetched email UID: {}", email.uid);
                emails.push(email);
            }
            Ok(emails)
        }

        debug!("Fetching {} UIDs: {:?}", uids.len(), uids);
        // Some IMAP servers return non-standard FLAGS or raw UTF-8 inside
        // ENVELOPE fields that async-imap's parser rejects. Keep full-message
        // sync independent from those parsed fields and derive headers from
        // the RFC822 body instead.
        let mut emails = match fetch_sequence(&self.session, uids).await {
            Ok(emails) => emails,
            Err(err) if uids.len() > 1 => {
                warn!(
                    "Batch fetch failed for {} UIDs, retrying messages individually: {}",
                    uids.len(),
                    err
                );
                let mut retry_emails = Vec::new();
                for uid in uids {
                    match fetch_sequence(&self.session, &[*uid]).await {
                        Ok(mut fetched) => retry_emails.append(&mut fetched),
                        Err(retry_err) => warn!(
                            "Skipping UID {} after individual fetch failed: {}",
                            uid, retry_err
                        ),
                    }
                }
                retry_emails
            }
            Err(err) => return Err(err),
        };
        emails.sort_by_key(|email| email.uid);
        debug!(
            "Fetch complete: requested {} UIDs, received {} emails",
            uids.len(),
            emails.len()
        );
        if emails.len() != uids.len() {
            warn!(
                "UID mismatch: requested {}, received {}. Missing UIDs: {:?}",
                uids.len(),
                emails.len(),
                uids.iter()
                    .filter(|uid| !emails.iter().any(|e| e.uid == **uid))
                    .collect::<Vec<_>>()
            );
        }
        Ok(emails)
    }

    async fn fetch_flag_changes(
        &self,
        folder: &str,
        since: Option<u64>,
    ) -> Result<FlagChanges, ImapError> {
        let mut session_guard = self.session.lock().await;
        let result = flag_changes::fetch_flag_changes(&mut session_guard, folder, since).await;
        // It selected `folder`; after a failure nothing may be selected.
        *self.current_folder.lock().await = result.as_ref().ok().map(|_| folder.to_string());
        result
    }

    async fn fetch_flags(&self, uids: &[u32]) -> Result<Vec<(u32, Vec<String>)>, ImapError> {
        let mut session_guard = self.session.lock().await;
        let sequence = uids
            .iter()
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut fetch_stream = session_guard
            .uid_fetch(&sequence, "FLAGS")
            .await
            .map_err(ImapError::from)?;
        let mut results = Vec::new();
        while let Some(fetch_result) = fetch_stream.try_next().await.map_err(ImapError::from)? {
            if let Some(uid) = fetch_result.uid {
                let mut seen_flags = std::collections::HashSet::new();
                let flags: Vec<String> = fetch_result
                    .flags()
                    .map(|f| format!("{:?}", f))
                    .filter(|f| seen_flags.insert(f.clone()))
                    .collect();
                results.push((uid, flags));
            }
        }
        Ok(results)
    }

    async fn fetch_message_id(&self, uid: u32) -> Result<Option<String>, ImapError> {
        let mut session_guard = self.session.lock().await;
        // BODY[HEADER], not ENVELOPE: the ENVELOPE parser rejects some real-world messages.
        let fetch_stream = session_guard
            .uid_fetch(uid.to_string(), "(UID BODY.PEEK[HEADER])")
            .await
            .map_err(ImapError::from)?;
        let fetches: Vec<_> = fetch_stream.try_collect().await.map_err(ImapError::from)?;
        Ok(fetches.iter().find_map(|fetch| {
            let headers = mail_parser::MessageParser::default().parse(fetch.header()?)?;
            headers.message_id().map(str::to_string)
        }))
    }

    async fn move_email(
        &self,
        uid: u32,
        from_folder: &str,
        to_folder: &str,
    ) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        session_guard
            .select(from_folder)
            .await
            .map_err(ImapError::from)?;
        {
            let mut folder_guard = self.current_folder.lock().await;
            *folder_guard = Some(from_folder.to_string());
        }
        let sequence = uid.to_string();

        let move_result = session_guard.uid_mv(&sequence, to_folder).await;
        if move_result.is_ok() {
            return Ok(());
        }

        debug!("MOVE command failed, falling back to COPY+DELETE");

        session_guard
            .uid_copy(&sequence, to_folder)
            .await
            .map_err(|e| ImapError::Other(format!("Failed to copy message: {}", e)))?;
        let store_stream = session_guard
            .uid_store(&sequence, r#"+FLAGS (\Deleted)"#)
            .await
            .map_err(|e| ImapError::Other(format!("Failed to mark as deleted: {}", e)))?;
        store_stream
            .try_collect::<Vec<_>>()
            .await
            .map_err(|e| ImapError::Other(format!("Failed to process store results: {}", e)))?;

        targeted_expunge::expunge_only(&mut session_guard, &[uid]).await?;

        Ok(())
    }

    async fn store_flags(
        &self,
        uids: &[u32],
        operation: FlagOperation,
        flags: &[String],
    ) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        let sequence = uids
            .iter()
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let flags_str = flags.join(" ");
        let op_str = match operation {
            FlagOperation::Add => format!("+FLAGS ({})", flags_str),
            FlagOperation::Remove => format!("-FLAGS ({})", flags_str),
            FlagOperation::Set => format!("FLAGS ({})", flags_str),
        };
        let stream = session_guard.uid_store(&sequence, &op_str).await?;
        stream
            .try_collect::<Vec<_>>()
            .await
            .map(|_| ())
            .map_err(ImapError::from)
    }

    async fn append(
        &self,
        folder: &str,
        content: &[u8],
        flags: &[String],
    ) -> Result<(), ImapError> {
        self.append_with_date(folder, content, flags, None).await
    }

    async fn append_dated(
        &self,
        folder: &str,
        content: &[u8],
        flags: &[String],
        internal_date: &str,
    ) -> Result<(), ImapError> {
        self.append_with_date(folder, content, flags, Some(internal_date))
            .await
    }

    async fn fetch_raw_message(&self, uid: u32) -> Result<Vec<u8>, ImapError> {
        let mut session_guard = self.session.lock().await;
        let sequence = uid.to_string();
        let mut fetch_stream = session_guard
            .uid_fetch(&sequence, "BODY.PEEK[]")
            .await
            .map_err(ImapError::from)?;
        if let Some(fetch_result) = fetch_stream.try_next().await.map_err(ImapError::from)? {
            fetch_result
                .body()
                .map(|b| b.to_vec())
                .ok_or_else(|| ImapError::MissingData("Message body not found".to_string()))
        } else {
            Err(ImapError::MissingData(
                "No fetch result found for UID".to_string(),
            ))
        }
    }

    async fn expunge(&self) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        let stream = session_guard.expunge().await?;
        stream
            .try_collect::<Vec<_>>()
            .await
            .map(|_| ())
            .map_err(ImapError::from)
    }

    async fn expunge_uids(&self, uids: &[u32]) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        targeted_expunge::expunge_only(&mut session_guard, uids)
            .await
            .map(|_| ())
    }

    async fn copy_messages(&self, uids: &[u32], to_folder: &str) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        let sequence = uids
            .iter()
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>()
            .join(",");
        session_guard
            .uid_copy(&sequence, to_folder)
            .await
            .map_err(|e| ImapError::Other(format!("Failed to copy messages: {}", e)))?;
        Ok(())
    }

    async fn move_messages(
        &self,
        uids: &[u32],
        from_folder: &str,
        to_folder: &str,
    ) -> Result<(), ImapError> {
        if uids.is_empty() {
            return Ok(());
        }
        self.ensure_folder_selected(from_folder).await?;
        let mut session_guard = self.session.lock().await;
        let sequence = uids
            .iter()
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let move_result = session_guard.uid_mv(&sequence, to_folder).await;
        if move_result.is_ok() {
            debug!("Batch MOVE command succeeded for {} messages", uids.len());
            return Ok(());
        }

        debug!("Batch MOVE command failed, falling back to COPY+DELETE+EXPUNGE.");

        session_guard
            .uid_copy(&sequence, to_folder)
            .await
            .map_err(|e| ImapError::Other(format!("Failed to copy messages: {}", e)))?;

        let store_stream = session_guard
            .uid_store(&sequence, r#"+FLAGS (\Deleted)"#)
            .await
            .map_err(|e| ImapError::Other(format!("Failed to mark messages as deleted: {}", e)))?;
        store_stream
            .try_collect::<Vec<_>>()
            .await
            .map_err(|e| ImapError::Other(format!("Failed to process store results: {}", e)))?;

        targeted_expunge::expunge_only(&mut session_guard, uids).await?;
        drop(session_guard);

        info!(
            "Successfully moved {} messages from {} to {} using COPY+DELETE+EXPUNGE",
            uids.len(),
            from_folder,
            to_folder
        );
        Ok(())
    }

    async fn mark_as_deleted(&self, uids: &[u32]) -> Result<(), ImapError> {
        if uids.is_empty() {
            return Ok(());
        }
        debug!("Marking {} messages as deleted", uids.len());
        self.store_flags(uids, FlagOperation::Add, &[String::from(r"\Deleted")])
            .await?;
        info!("Successfully marked {} messages as deleted", uids.len());
        Ok(())
    }

    async fn delete_messages(&self, uids: &[u32]) -> Result<(), ImapError> {
        if uids.is_empty() {
            return Ok(());
        }
        debug!(
            "Deleting {} messages (mark as deleted + expunge)",
            uids.len()
        );
        self.mark_as_deleted(uids).await?;
        self.expunge_uids(uids).await?;
        info!("Successfully deleted {} messages permanently", uids.len());
        Ok(())
    }

    async fn undelete_messages(&self, uids: &[u32]) -> Result<(), ImapError> {
        if uids.is_empty() {
            return Ok(());
        }
        debug!("Removing \\Deleted flag from {} messages", uids.len());
        self.store_flags(uids, FlagOperation::Remove, &[String::from(r"\Deleted")])
            .await?;
        info!("Successfully undeleted {} messages", uids.len());
        Ok(())
    }

    async fn noop(&self) -> Result<(), ImapError> {
        let mut session_guard = self.session.lock().await;
        session_guard.noop().await.map_err(ImapError::from)?;
        debug!("Successfully sent NOOP keepalive command");
        Ok(())
    }
}
