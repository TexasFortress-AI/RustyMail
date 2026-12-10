// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The search box: ranked search over every folder and account, and the summary
//! of everything to and from one person.

use super::*;
use crate::dashboard::services::mail_search::{
    MailSearchRequest, MailSearchResults, DEFAULT_CONVERSATION_LIMIT,
};
use chrono::{Duration, Utc};

#[derive(Debug, Deserialize)]
pub struct MailSearchParams {
    /// The typed text. May be empty when a filter is given.
    q: Option<String>,
    /// One account; every account when left out.
    account_id: Option<String>,
    /// A folder and everything under it.
    folder: Option<String>,
    /// An email address: mail from it or to it.
    person: Option<String>,
    /// Only mail of the last so many days.
    since_days: Option<i64>,
    has_attachment: Option<bool>,
    /// Conversations to return.
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct PersonSummaryParams {
    address: Option<String>,
    account_id: Option<String>,
}

#[derive(Serialize)]
struct MailSearchResponse {
    #[serde(flatten)]
    results: MailSearchResults,
    /// Emails not in the search index yet (a first start, or a sync in progress).
    pending_index: i64,
}

/// GET /search — finds mail by text and filters, best match first, one entry per
/// conversation. At least one of `q`, `person`, `folder`, `since_days` or
/// `has_attachment` must be given.
pub async fn search_mail(
    state: Data<DashboardState>,
    query: web::Query<MailSearchParams>,
) -> Result<impl Responder, ApiError> {
    let request = search_request(query.into_inner(), &state).await?;
    let results = state
        .cache_service
        .search_mail(&request)
        .await
        .map_err(|e| ApiError::InternalError(format!("Search failed: {}", e)))?;
    let pending_index = state
        .cache_service
        .pending_search_index_count()
        .await
        .map_err(|e| ApiError::InternalError(format!("Search index state unknown: {}", e)))?;

    Ok(HttpResponse::Ok().json(MailSearchResponse {
        results,
        pending_index,
    }))
}

/// GET /search/person — how much mail there is from and to `address`, since when,
/// and the folders most of it is in.
pub async fn get_person_summary(
    state: Data<DashboardState>,
    query: web::Query<PersonSummaryParams>,
) -> Result<impl Responder, ApiError> {
    let params = query.into_inner();
    let address = non_empty(params.address)
        .ok_or_else(|| ApiError::BadRequest("address parameter is required".to_string()))?;
    let account_id = match non_empty(params.account_id) {
        Some(id) => Some(validate_account_exists(&id, &state).await?),
        None => None,
    };
    let summary = state
        .cache_service
        .person_summary(&address, account_id.as_deref())
        .await
        .map_err(|e| ApiError::InternalError(format!("Person summary failed: {}", e)))?;
    Ok(HttpResponse::Ok().json(summary))
}

/// What `params` ask for, checked: text or a filter is given and a named account
/// exists. Mail that arrived since the last search is indexed first.
pub(super) async fn search_request(
    params: MailSearchParams,
    state: &Data<DashboardState>,
) -> Result<MailSearchRequest, ApiError> {
    let text = params.q.unwrap_or_default();
    let has_attachment = params.has_attachment.unwrap_or(false);
    let person = non_empty(params.person);
    let folder = non_empty(params.folder);
    if text.trim().is_empty()
        && person.is_none()
        && folder.is_none()
        && params.since_days.is_none()
        && !has_attachment
    {
        return Err(ApiError::BadRequest(
            "give a search text (q) or at least one filter".to_string(),
        ));
    }
    let account_id = match non_empty(params.account_id) {
        Some(id) => Some(validate_account_exists(&id, state).await?),
        None => None,
    };
    if let Err(e) = state.cache_service.index_pending_emails().await {
        warn!("Search index could not be brought up to date: {}", e);
    }
    Ok(MailSearchRequest {
        query: text,
        account_id,
        folder,
        person,
        since: params
            .since_days
            .map(|days| Utc::now() - Duration::days(days)),
        has_attachment,
        limit: params.limit.unwrap_or(DEFAULT_CONVERSATION_LIMIT),
    })
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}
