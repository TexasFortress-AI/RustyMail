// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Triage one account: find new messages, classify them, record proposals.
//!
//! Read-only on the mailbox: SELECT, UID SEARCH and BODY.PEEK[] fetches, which
//! do not set \Seen. Nothing is moved, flagged or deleted.
//!
//! The first run works through the whole folder, oldest first; the watermark
//! is saved after every batch, so an interrupted run resumes where it stopped
//! and later runs only see UIDs above it.

use super::answered::answered_uids;
use super::auth_servers::TrustedAuthServers;
use super::classifier::Classifier;
use super::counterparty::{counterparty, is_new_counterparty};
use super::destinations::FolderResolver;
use super::folders::FolderMap;
use super::guards::ModelGuards;
use super::lists::ListRules;
use super::message::TriageMessage;
use super::people::{owner_accounts, KnownPeople};
use super::pinned::{stays_filed, stays_rescued};
use super::rules::{apply_rules, bulk_mail_default, SenderRules};
use super::scan::{advance, plan_scan, scan_window, select_uids};
use super::sender_auth::trust_results_from;
use super::store::{bare_message_id, MessageRef, TriageStore, Watermark};
use super::{Bucket, Proposal, ProposalSource};
use crate::imap::account_connect::ImapAccount;
use crate::imap::client::ImapClient;
use crate::imap::session::AsyncImapSessionWrapper;
use log::{info, warn};
use std::collections::HashSet;

mod batch;

pub type Client = ImapClient<AsyncImapSessionWrapper>;
type RunError = Box<dyn std::error::Error>;

#[derive(Debug, Clone, Copy, Default)]
pub struct RunOptions {
    pub since_days: Option<u32>,
    /// Days of recent mail a folder triage has never seen is scanned from
    /// (TRIAGE_FIRST_RUN_DAYS); None scans its whole history.
    pub first_run_days: Option<u32>,
    pub limit: Option<usize>,
    /// Classify and log, but write no proposals and leave the watermark alone.
    pub dry_run: bool,
}

#[derive(Debug, Default)]
pub struct AccountSummary {
    pub account: String,
    pub examined: usize,
    pub by_rule: usize,
    pub by_model: usize,
    pub unparseable: usize,
    /// Highest UID triaged so far in this folder.
    pub watermark: Option<u32>,
    /// Why the run stopped before the end (model unavailable, etc.).
    pub stopped_early: Option<String>,
    /// Spam-folder review: messages triage itself filed as Spam (they stay
    /// unless the owner corrects them).
    pub filed_by_triage: usize,
    /// Servers that wrote a message's topmost Authentication-Results without
    /// being trusted for this account (their results were ignored).
    pub untrusted_auth_servers: std::collections::BTreeSet<String>,
}

/// Which folder a pass reads, and what a verdict there means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The INBOX: a proposal says where a message should go from there.
    Inbox,
    /// The spam folder the mail server filled: a Spam verdict, or a verdict
    /// the guards hold for the owner, means the message stays; anything else
    /// proposes rescuing it.
    Junk,
}

/// One pass over one folder.
struct Pass<'a> {
    folder: &'a str,
    role: Role,
    /// Message-IDs whose verdict the owner settled: in the spam folder, mail
    /// triage filed as Spam; in the INBOX, mail rescued from the spam folder.
    pinned: HashSet<String>,
}

pub struct TriageRunner<C: Classifier> {
    pub store: TriageStore,
    pub classifier: C,
    pub guards: ModelGuards,
    pub senders: SenderRules,
    pub lists: ListRules,
    pub code_window: chrono::Duration,
    pub folder: String,
    pub fetch_batch: usize,
    pub excerpt_chars: usize,
    /// Body characters kept for a second-pass model (at least `excerpt_chars`).
    pub fuller_excerpt_chars: usize,
    /// All the owner's triaged accounts; their Sent folders define who the
    /// owner corresponds with.
    pub owner_accounts: Vec<String>,
    /// Domains of platforms that deliver mail on someone's behalf; for their
    /// mail the counterparty is the person in Reply-To.
    pub platform_domains: Vec<String>,
    /// The receiving servers whose Authentication-Results each account believes.
    pub auth_servers: TrustedAuthServers,
    /// Review each account's spam folder too (TRIAGE_REVIEW_JUNK), finding
    /// the folder through this map; None turns the review off.
    pub junk_review: Option<FolderMap>,
}

impl<C: Classifier> TriageRunner<C> {
    pub async fn run_account(
        &self,
        account: &ImapAccount,
        options: RunOptions,
    ) -> Result<AccountSummary, RunError> {
        let client = account.connect().await?;
        let result = self
            .triage_folder(&client, &account.email_address, options)
            .await;
        if let Err(e) = client.logout().await {
            warn!("Failed to log out of {}: {}", account.email_address, e);
        }
        result
    }

    /// Review the account's spam folder (the one the server marks \\Junk, or
    /// the configured one), if the review is on and the folder exists.
    pub async fn review_junk(
        &self,
        account: &ImapAccount,
        options: RunOptions,
    ) -> Result<Option<AccountSummary>, RunError> {
        let Some(folders) = &self.junk_review else {
            return Ok(None);
        };
        let account_id = &account.email_address;
        let client = account.connect().await?;
        let result = async {
            let resolver = FolderResolver::new(&client, account_id, folders).await?;
            let Some(junk) = resolver.existing_folder(Bucket::Spam) else {
                info!("{}: no spam folder to review", account_id);
                return Ok(None);
            };
            self.triage_junk(&client, account_id, &junk, options)
                .await
                .map(Some)
        }
        .await;
        if let Err(e) = client.logout().await {
            warn!("Failed to log out of {}: {}", account_id, e);
        }
        result
    }

    /// Review `folder` as a spam folder over an open connection; the entry
    /// point for tests. Mail triage itself filed as Spam is left alone.
    pub async fn triage_junk(
        &self,
        client: &Client,
        account_id: &str,
        folder: &str,
        options: RunOptions,
    ) -> Result<AccountSummary, RunError> {
        let pass = Pass {
            folder,
            role: Role::Junk,
            pinned: self.store.filed_as_spam(account_id).await?,
        };
        self.triage_pass(client, account_id, &pass, options).await
    }

    /// Triage the INBOX (TRIAGE_FOLDER) over an open connection; the entry point for tests.
    pub async fn triage_folder(
        &self,
        client: &Client,
        account_id: &str,
        options: RunOptions,
    ) -> Result<AccountSummary, RunError> {
        let pass = Pass {
            folder: &self.folder,
            role: Role::Inbox,
            pinned: self
                .store
                .rescued_from_spam(account_id, &self.folder)
                .await?,
        };
        self.triage_pass(client, account_id, &pass, options).await
    }

    async fn triage_pass(
        &self,
        client: &Client,
        account_id: &str,
        pass: &Pass<'_>,
        options: RunOptions,
    ) -> Result<AccountSummary, RunError> {
        let mut summary = AccountSummary {
            account: account_id.to_string(),
            ..Default::default()
        };
        let mailbox = client.select_folder(pass.folder).await?;
        let uidvalidity = mailbox
            .uid_validity
            .ok_or("server did not report UIDVALIDITY")?;
        let stored = self.store.watermark(account_id, pass.folder).await?;
        let mut watermark = stored
            .filter(|w| w.uidvalidity == uidvalidity)
            .map(|w| w.last_uid);
        summary.watermark = watermark;
        let today = chrono::Utc::now().date_naive();
        // A folder never triaged starts with recent mail; the run then records
        // its stopping point (unlike a --since-days backfill, which never does).
        let window = scan_window(
            options.since_days,
            options.first_run_days,
            watermark.is_some(),
        );
        let plan = plan_scan(stored, uidvalidity, window, today);

        let found = client.search_emails(&plan.criteria).await?;
        let proposed = self
            .store
            .proposed_uids(account_id, pass.folder, uidvalidity)
            .await?;
        let uids = select_uids(&found, plan.above, &proposed, options.limit);
        let owner = owner_accounts(&self.owner_accounts, account_id);
        let known = KnownPeople::load(self.store.pool(), &owner).await?;
        info!(
            "{} {}: {} message(s) to triage ({})",
            account_id,
            pass.folder,
            uids.len(),
            plan.criteria
        );

        for batch in uids.chunks(self.fetch_batch) {
            let last_done = self
                .triage_batch(
                    client,
                    pass,
                    uidvalidity,
                    batch,
                    &known,
                    options,
                    &mut summary,
                )
                .await?;
            // A since-days backfill reaches below the watermark; it never moves it back.
            if options.dry_run || options.since_days.is_some() {
                if summary.stopped_early.is_some() {
                    break;
                }
                continue;
            }
            if let Some(last_uid) = advance(watermark, last_done) {
                if Some(last_uid) != watermark {
                    let saved = Watermark {
                        uidvalidity,
                        last_uid,
                    };
                    self.store
                        .set_watermark(account_id, pass.folder, saved)
                        .await?;
                    watermark = Some(last_uid);
                }
            }
            if summary.stopped_early.is_some() {
                break;
            }
        }
        summary.watermark = watermark;
        self.report_untrusted_auth_servers(&summary);
        Ok(summary)
    }

    /// Say once per pass when no trusted server is configured for an account,
    /// naming the servers that wrote its mail's results (which were ignored).
    fn report_untrusted_auth_servers(&self, summary: &AccountSummary) {
        let seen = &summary.untrusted_auth_servers;
        if self.auth_servers.for_account(&summary.account).is_empty() && !seen.is_empty() {
            warn!(
                "{}: TRIAGE_AUTHSERV_IDS trusts no server for this account, so no \
                 Authentication-Results were believed; they were written by: {}",
                summary.account,
                seen.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        } else if !seen.is_empty() {
            info!(
                "{}: ignored Authentication-Results from untrusted writers: {}",
                summary.account,
                seen.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        }
    }
}
