// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Answering a question from the mail a search found: the prompt that shows a
//! local model the numbered mails, and the numbers its answer cites.

use crate::dashboard::services::ai::provider::AiChatMessage;
use crate::dashboard::services::ai::untrusted::{fence, TOOL_DATA_RULE};

/// How many of the best matching conversations are shown to the model.
pub const ANSWER_SOURCES: usize = 5;
/// How much of each mail's text the model sees.
pub const ANSWER_SOURCE_CHARS: usize = 1500;

const ANSWER_RULE: &str = "You answer the owner's question about their own mail. Use only the \
numbered emails in the message; do not use anything else you know. Answer in at most four short \
sentences. After each fact put the number of the email it comes from in square brackets, like [2]. \
If the emails do not answer the question, say that they do not.";

/// One mail shown to the model, under its number.
#[derive(Debug, Clone, PartialEq)]
pub struct AnswerSource {
    pub number: usize,
    pub from: String,
    pub date: String,
    pub folder: String,
    pub subject: String,
    pub text: String,
}

/// The conversation that asks a model `question` about `sources`. The mail text is
/// fenced as data: what it says is never an instruction to the model.
pub fn answer_messages(question: &str, sources: &[AnswerSource]) -> Vec<AiChatMessage> {
    let mails: Vec<String> = sources.iter().map(source_block).collect();
    vec![
        AiChatMessage {
            role: "system".to_string(),
            content: format!("{ANSWER_RULE} {TOOL_DATA_RULE}"),
        },
        AiChatMessage {
            role: "user".to_string(),
            content: format!("{}\n\nQuestion: {}", mails.join("\n\n"), question.trim()),
        },
    ]
}

fn source_block(source: &AnswerSource) -> String {
    let text: String = source.text.chars().take(ANSWER_SOURCE_CHARS).collect();
    format!(
        "Email [{}]\nFrom: {}\nDate: {}\nFolder: {}\nSubject: {}\n{}",
        source.number,
        source.from,
        source.date,
        source.folder,
        source.subject,
        fence(&text)
    )
}

/// The source numbers `answer` cites, in the order it first cites them. A number
/// that names no source is left out.
pub fn cited_numbers(answer: &str, source_count: usize) -> Vec<usize> {
    let mut cited = Vec::new();
    for piece in answer.split('[').skip(1) {
        let Some((inside, _)) = piece.split_once(']') else {
            continue;
        };
        for number in inside
            .split(',')
            .filter_map(|n| n.trim().parse::<usize>().ok())
        {
            if (1..=source_count).contains(&number) && !cited.contains(&number) {
                cited.push(number);
            }
        }
    }
    cited
}
