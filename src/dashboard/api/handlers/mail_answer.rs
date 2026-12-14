// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The search box asked a question: the answer a local model gives from the best
//! matching mails, and which of them it cites.

use super::mail_search::{search_request, MailSearchParams};
use super::*;
use crate::dashboard::services::mail_search::answer::{
    answer_messages, cited_numbers, AnswerSource, ANSWER_SOURCES,
};
use crate::dashboard::services::mail_search::marked_text::plain;
use crate::dashboard::services::mail_search::{MailHit, MailSearchRequest};

#[derive(Serialize)]
struct MailAnswerResponse {
    answer: String,
    /// The mails the model was shown; a mail's number is its place here, from 1.
    sources: Vec<MailHit>,
    /// The numbers the answer cites.
    cited: Vec<usize>,
}

/// GET /search/answer — takes what GET /search takes, shows a local model the best
/// matching mails and returns its answer to `q`.
pub async fn answer_from_mail(
    state: Data<DashboardState>,
    query: web::Query<MailSearchParams>,
) -> Result<impl Responder, ApiError> {
    let request = MailSearchRequest {
        limit: ANSWER_SOURCES,
        ..search_request(query.into_inner(), &state).await?
    };
    if request.query.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "a question (q) is required".to_string(),
        ));
    }
    let found = state
        .cache_service
        .search_mail(&request)
        .await
        .map_err(|e| ApiError::InternalError(format!("Search failed: {}", e)))?;
    let hits: Vec<MailHit> = found.conversations.into_iter().map(|c| c.top).collect();
    if hits.is_empty() {
        return Err(ApiError::NotFound(
            "no mail matches the question".to_string(),
        ));
    }

    let mut sources = Vec::with_capacity(hits.len());
    for (index, hit) in hits.iter().enumerate() {
        let text = state
            .cache_service
            .mail_body_text(hit.id)
            .await
            .map_err(|e| ApiError::InternalError(format!("Mail text unavailable: {}", e)))?;
        sources.push(answer_source(index + 1, hit, text));
    }
    let answer = state
        .ai_service
        .generate_reply(&answer_messages(&request.query, &sources))
        .await
        .map_err(|e| ApiError::AiServiceError(e.to_string()))?;
    let cited = cited_numbers(&answer, hits.len());
    Ok(HttpResponse::Ok().json(MailAnswerResponse {
        answer: answer.trim().to_string(),
        sources: hits,
        cited,
    }))
}

fn answer_source(number: usize, hit: &MailHit, text: String) -> AnswerSource {
    AnswerSource {
        number,
        from: hit
            .from_name
            .clone()
            .or_else(|| hit.from_address.clone())
            .unwrap_or_default(),
        date: hit.date.map(|date| date.to_rfc2822()).unwrap_or_default(),
        folder: hit.folder.clone(),
        subject: plain(&hit.subject),
        text,
    }
}
