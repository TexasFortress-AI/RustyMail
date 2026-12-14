// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A first reading of a mail: is it for deciding one at a time or in a batch, and
//! what will the owner most likely do with it. Rules only, so the same mail always
//! reads the same; a triage proposal, where one exists, is taken into account.

use serde::{Deserialize, Serialize};

/// Mail from people, and automatic mail that matters, is decided one at a time.
/// The rest is decided a sender at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lane {
    OneAtATime,
    Batch,
}

/// What can be done with a mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    File,
    Respond,
    Defer,
    Delegate,
    Forward,
    Trash,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::File => "file",
            Outcome::Respond => "respond",
            Outcome::Defer => "defer",
            Outcome::Delegate => "delegate",
            Outcome::Forward => "forward",
            Outcome::Trash => "trash",
        }
    }
}

/// What the reading goes by.
#[derive(Debug, Clone, Default)]
pub struct MailFacts<'a> {
    pub from_address: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    /// The bucket `rustymail-triage` proposed, when it has looked at this mail.
    pub triage_bucket: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub lane: Lane,
    pub outcome: Outcome,
    pub reason: String,
}

/// Mailbox names that programs send from.
const AUTOMATIC_SENDERS: &[&str] = &[
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "notification",
    "notify",
    "receipt",
    "news",
    "promo",
    "marketing",
    "deals",
    "offers",
    "tracking",
    "mailer",
    "alerts",
    "updates",
    "billing",
    "notices",
    "claims",
    "bounce",
    "automated",
];
/// Automatic senders that only advertise.
const ADVERTISING_SENDERS: &[&str] = &["promo", "marketing", "deals", "offers"];
/// Words that make automatic mail worth a look of its own: money owed, legal
/// trouble, permits and deadlines.
const MATTERS: &[&str] = &[
    "past due",
    "overdue",
    "lien",
    "final notice",
    "notice of intent",
    "expire",
    "deadline",
    "due by",
    "permit",
    "inspection",
    "collections",
    "attorney",
    "subpoena",
    "summons",
    "payment required",
    "suspend",
    "cancel",
    "violation",
];
/// What a mail that wants an answer tends to say.
const ASKS: &[&str] = &[
    "?",
    "please",
    "can you",
    "could you",
    "let me know",
    "need an answer",
    "need your",
    "needs your",
    "ok to",
];
const TRIAGE_BATCH: &[&str] = &[
    "spam", "noise", "lists", "alerts", "receipts", "repos", "trash",
];
const TRIAGE_DISCARD: &[&str] = &["spam", "trash"];
const TRIAGE_NEEDS_REPLY: &str = "needs reply";
const TRIAGE_MATTERS: &[&str] = &["legal", "credit", "accounting"];

fn local_part(address: &str) -> String {
    address.split('@').next().unwrap_or_default().to_lowercase()
}

fn first_found<'a>(text: &str, words: &[&'a str]) -> Option<&'a str> {
    words.iter().copied().find(|word| text.contains(word))
}

pub fn read_mail(facts: &MailFacts) -> Reading {
    let sender = local_part(facts.from_address);
    let text = format!("{}\n{}", facts.subject, facts.body).to_lowercase();
    let bucket = facts.triage_bucket.map(str::to_lowercase);
    let bucket = bucket.as_deref();

    let is_automatic = AUTOMATIC_SENDERS.iter().any(|name| sender.contains(name))
        || text.contains("unsubscribe")
        || bucket.is_some_and(|b| TRIAGE_BATCH.contains(&b));
    let matters = first_found(&text, MATTERS);
    let triage_matters = bucket.is_some_and(|b| TRIAGE_MATTERS.contains(&b));

    if !is_automatic {
        let asks = bucket == Some(TRIAGE_NEEDS_REPLY) || first_found(&text, ASKS).is_some();
        return if asks {
            reading(
                Lane::OneAtATime,
                Outcome::Respond,
                "A person wrote and asks for something.",
            )
        } else {
            reading(
                Lane::OneAtATime,
                Outcome::File,
                "A person wrote; nothing is asked.",
            )
        };
    }
    if let Some(word) = matters {
        let reason =
            format!("Automatic mail, but it mentions \"{word}\": worth a look of its own.");
        return Reading {
            lane: Lane::OneAtATime,
            outcome: Outcome::Defer,
            reason,
        };
    }
    if triage_matters {
        return reading(
            Lane::OneAtATime,
            Outcome::Defer,
            "Automatic mail that triage marked as money or legal.",
        );
    }
    let advertises = ADVERTISING_SENDERS.iter().any(|name| sender.contains(name))
        || bucket.is_some_and(|b| TRIAGE_DISCARD.contains(&b));
    if advertises {
        reading(Lane::Batch, Outcome::Trash, "Advertising.")
    } else {
        reading(
            Lane::Batch,
            Outcome::File,
            "Automatic mail; nothing is asked of you.",
        )
    }
}

fn reading(lane: Lane, outcome: Outcome, reason: &str) -> Reading {
    Reading {
        lane,
        outcome,
        reason: reason.to_string(),
    }
}
