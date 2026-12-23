// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! TriageRunner: classifying one batch of messages and recording a proposal for each.

use super::*;

impl<C: Classifier> TriageRunner<C> {
    /// Classify one batch; returns the highest UID finished in order.
    pub(super) async fn triage_batch(
        &self,
        client: &Client,
        pass: &Pass<'_>,
        uidvalidity: u32,
        batch: &[u32],
        known: &KnownPeople,
        options: RunOptions,
        summary: &mut AccountSummary,
    ) -> Result<Option<u32>, RunError> {
        let account_id = summary.account.clone();
        let account_id = account_id.as_str();
        let mut emails = client.fetch_emails(batch).await?;
        emails.sort_by_key(|e| e.uid);
        let flagged_answered = answered_uids(client, batch).await;
        let mut last_done = None;
        for email in emails {
            summary.examined += 1;
            let parsed = email.body.as_deref().and_then(|raw| {
                TriageMessage::from_raw_with_fuller(
                    email.uid,
                    raw,
                    self.excerpt_chars,
                    self.fuller_excerpt_chars,
                )
            });
            let Some(mut message) = parsed else {
                warn!(
                    "{}: uid {} could not be parsed; skipped",
                    account_id, email.uid
                );
                summary.unparseable += 1;
                last_done = Some(email.uid);
                continue;
            };
            let pinned = message
                .message_id
                .as_deref()
                .map(bare_message_id)
                .is_some_and(|id| pass.pinned.contains(&id));
            if email.internal_date.is_some() {
                message.received_at = email.internal_date;
            }
            let trusted = self.auth_servers.for_account(account_id);
            if let Some(writer) = trust_results_from(&mut message, trusted) {
                summary.untrusted_auth_servers.insert(writer);
            }
            message.from_correspondent = known.contains(&message.from_address);
            message.new_counterparty = is_new_counterparty(&message, known, &self.platform_domains);
            message.answered = flagged_answered.contains(&message.uid) || known.answered(&message);
            let proposal = match self.propose(&message, known, pass.role).await {
                // The owner settled it earlier: today's verdict is shown, but
                // only the owner's correction moves it.
                Ok(p) if pinned && pass.role == Role::Junk => {
                    summary.filed_by_triage += 1;
                    stays_filed(p)
                }
                Ok(p) if pinned => stays_rescued(p),
                Ok(p) => p,
                Err(e) => {
                    summary.stopped_early = Some(e);
                    return Ok(last_done);
                }
            };
            match proposal.source {
                ProposalSource::Rule => summary.by_rule += 1,
                ProposalSource::Model => summary.by_model += 1,
            }
            // No sender, subject or model reason in logs (#70); the report has them.
            info!(
                "{} uid {} -> {} ({}{})",
                account_id,
                message.uid,
                proposal.bucket,
                proposal.source.as_str(),
                proposal
                    .confidence
                    .map(|c| format!(" {:.2}", c))
                    .unwrap_or_default()
            );
            if !options.dry_run {
                self.record(account_id, pass.folder, uidvalidity, &message, &proposal)
                    .await?;
            }
            last_done = Some(message.uid);
        }
        Ok(last_done)
    }

    async fn propose(
        &self,
        message: &TriageMessage,
        known: &KnownPeople,
        role: Role,
    ) -> Result<Proposal, String> {
        let rule = apply_rules(message, &self.senders, self.code_window)
            .or_else(|| self.lists.proposal(message));
        if let Some(rule) = rule {
            return Ok(rule);
        }
        let proposal = self.classifier.classify(message).await?;
        // In the spam folder a held verdict means the message stays there:
        // phishing the server caught is never rescued on a model's word. When
        // both the server and the model agree it is Spam, approved-org trust
        // must not rescue it either (only a direct human correspondent can).
        if role == Role::Junk {
            if proposal.bucket == Bucket::Spam && !known.contains(&message.from_address) {
                return Ok(proposal);
            }
            if let Some(hold) = self.guards.hold_in_spam(&proposal, message) {
                return Ok(Proposal {
                    reason: format!(
                        "stays in spam, {}; model said {} ({})",
                        hold.reason(),
                        proposal.bucket,
                        proposal.reason
                    ),
                    bucket: Bucket::Spam,
                    ..proposal
                });
            }
        }
        let held = self.guards.hold(&proposal, message).is_some();
        let model_bucket = proposal.bucket;
        let checked = self
            .guards
            .check(proposal, message, known, chrono::Utc::now());
        // A guard hold or overrule (new sender to verify, prompt injection,
        // correspondent, already replied) stays Keep even when the message
        // carries bulk headers such as List-Unsubscribe or Precedence: list.
        if held || (checked.bucket == Bucket::Keep && model_bucket != Bucket::Keep) {
            return Ok(checked);
        }
        // In the spam folder an unsubscribe header is no evidence of a real
        // newsletter (bulk phishing carries one too), so it never overrules a
        // Spam verdict there; measured on 405 rescued messages before shipping.
        if role == Role::Junk && checked.bucket == Bucket::Spam {
            return Ok(checked);
        }
        Ok(bulk_mail_default(message, checked))
    }

    async fn record(
        &self,
        account_id: &str,
        folder: &str,
        uidvalidity: u32,
        message: &TriageMessage,
        proposal: &Proposal,
    ) -> Result<(), sqlx::Error> {
        let reference = MessageRef {
            account_id,
            folder,
            uidvalidity,
            uid: message.uid,
            message_id: message.message_id.as_deref(),
            from_address: &message.from_address,
            subject: &message.subject,
            counterparty: counterparty(message, &self.platform_domains),
        };
        self.store
            .insert_proposal(&reference, proposal)
            .await
            .map(|_| ())
    }
}
