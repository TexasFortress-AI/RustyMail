// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Working through the inbox: the queue of suggestions, accepting one, undoing
//! it, and the Waiting-for and Tasks lists the decisions fill.

use super::*;
use crate::dashboard::services::process::processor::{
    DecideRequest, Decided, MailProcessor, ProcessError,
};
use crate::dashboard::services::process::queue::build_queue;
use crate::dashboard::services::process::{FollowUpKind, Outcome};

/// The folder that is processed when none is named.
const DEFAULT_PROCESS_FOLDER: &str = "INBOX";
/// How many of the newest decisions the log shows.
const RECENT_DECISIONS: i64 = 50;

impl From<ProcessError> for ApiError {
    fn from(error: ProcessError) -> Self {
        match error {
            ProcessError::Invalid(message) => ApiError::BadRequest(message),
            ProcessError::NotFound(message) => ApiError::NotFound(message),
            ProcessError::Cache(e) => ApiError::InternalError(e.to_string()),
            ProcessError::Mail(e) => ApiError::InternalError(e.to_string()),
        }
    }
}

fn cache_failure(error: impl std::fmt::Display) -> ApiError {
    ApiError::InternalError(error.to_string())
}

#[derive(Debug, Deserialize)]
pub struct ProcessQueueParams {
    account_id: String,
    folder: Option<String>,
}

/// GET /process/queue — the folder's mail in two lanes, each mail with what is
/// suggested for it. Nothing is changed by asking.
pub async fn get_process_queue(
    state: Data<DashboardState>,
    query: web::Query<ProcessQueueParams>,
) -> Result<impl Responder, ApiError> {
    let account_id = validate_account_exists(&query.account_id, &state).await?;
    let folder = query.folder.as_deref().unwrap_or(DEFAULT_PROCESS_FOLDER);
    let queue = build_queue(&state.cache_service, &account_id, folder)
        .await
        .map_err(cache_failure)?;
    Ok(HttpResponse::Ok().json(queue))
}

/// POST /process/decide — carries out what the owner accepted for one mail or a batch.
pub async fn decide_mail(
    state: Data<DashboardState>,
    body: web::Json<DecideRequest>,
) -> Result<impl Responder, ApiError> {
    let mut request = body.into_inner();
    request.account_id = validate_account_exists(&request.account_id, &state).await?;
    let decided = decide_and_refresh(&state, &request).await?;
    Ok(HttpResponse::Ok().json(decided))
}

/// Carries a decision out, then brings the folder the mail went to up to date in
/// the background: the mail has a new UID there, which only the server knows.
async fn decide_and_refresh(
    state: &Data<DashboardState>,
    request: &DecideRequest,
) -> Result<Decided, ApiError> {
    let decided = MailProcessor::new(&state.cache_service, &state.email_service)
        .decide(request)
        .await?;
    if let Some(folder) = decided.to_folder.clone() {
        let sync = state.sync_service.clone();
        let account_id = request.account_id.clone();
        tokio::spawn(async move {
            if let Err(e) = sync.sync_folder(&account_id, &folder).await {
                warn!("Could not resync {} after filing into it: {}", folder, e);
            }
        });
    }
    if decided.follow_up_id.is_some() {
        mirror_in_background(state);
    }
    Ok(decided)
}

#[derive(Debug, Deserialize)]
pub struct MoveEmailRequest {
    account_id: String,
    uid: u32,
    from_folder: String,
    to_folder: String,
}

/// POST /emails/move — files one mail from the mail list. Logged like a decision
/// made in Process, so it can be undone the same way.
pub async fn move_email(
    state: Data<DashboardState>,
    body: web::Json<MoveEmailRequest>,
) -> Result<impl Responder, ApiError> {
    let body = body.into_inner();
    let request = DecideRequest {
        account_id: validate_account_exists(&body.account_id, &state).await?,
        folder: body.from_folder,
        uids: vec![body.uid],
        outcome: Outcome::File,
        to_folder: Some(body.to_folder),
        create_folder: false,
        remember: false,
        follow_up: None,
    };
    let decided = decide_and_refresh(&state, &request).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({
        "success": true,
        "decision_id": decided.decision_ids.first(),
    })))
}

#[derive(Debug, Deserialize)]
pub struct UndoRequest {
    decision_id: Option<i64>,
    /// Undoes every mail of one approved batch.
    batch_id: Option<String>,
}

/// POST /process/undo — puts the mail back where it was. With `batch_id`, every
/// mail of that batch; the answer says how many went back and what could not.
pub async fn undo_decision(
    state: Data<DashboardState>,
    body: web::Json<UndoRequest>,
) -> Result<impl Responder, ApiError> {
    let cache = &state.cache_service;
    let decisions = match (&body.batch_id, body.decision_id) {
        (Some(batch_id), _) => cache
            .batch_decisions(batch_id)
            .await
            .map_err(cache_failure)?,
        (None, Some(id)) => cache
            .decision(id)
            .await
            .map_err(cache_failure)?
            .into_iter()
            .collect(),
        (None, None) => Vec::new(),
    };
    if decisions.is_empty() {
        return Err(ApiError::NotFound(
            "There is no such decision to undo.".to_string(),
        ));
    }
    let processor = MailProcessor::new(cache, &state.email_service);
    let mut undone = 0;
    let mut failed = Vec::new();
    let mut first_failure = None;
    let mut orphaned_cards = Vec::new();
    for decision in &decisions {
        // Read before the undo: it takes the decision's entries off the lists.
        let cards = cache.cards_of_decision(decision.id).await;
        match processor.undo(decision).await {
            Ok(()) => {
                undone += 1;
                orphaned_cards.extend(cards.unwrap_or_default());
            }
            Err(e) => {
                failed.push(format!("{}: {}", decision.subject, e));
                first_failure.get_or_insert(e);
            }
        }
    }
    retire_cards_in_background(&state, orphaned_cards);
    // The mail is back on the server; bring it back into the cache so it shows.
    let first = &decisions[0];
    if let Err(e) = state
        .sync_service
        .sync_folder(&first.account_id, &first.from_folder)
        .await
    {
        warn!(
            "Could not resync {} after an undo: {}",
            first.from_folder, e
        );
    }
    if let (0, Some(failure)) = (undone, first_failure) {
        return Err(failure.into());
    }
    Ok(HttpResponse::Ok().json(serde_json::json!({ "undone": undone, "failed": failed })))
}

#[derive(Debug, Deserialize)]
pub struct AccountParam {
    account_id: String,
}

/// GET /process/decisions — the account's newest decisions, newest first.
pub async fn get_recent_decisions(
    state: Data<DashboardState>,
    query: web::Query<AccountParam>,
) -> Result<impl Responder, ApiError> {
    let account_id = validate_account_exists(&query.account_id, &state).await?;
    let decisions = state
        .cache_service
        .recent_decisions(&account_id, RECENT_DECISIONS)
        .await
        .map_err(cache_failure)?;
    Ok(HttpResponse::Ok().json(decisions))
}

#[derive(Debug, Deserialize)]
pub struct ForgetFolderParams {
    account_id: String,
    sender: String,
}

/// DELETE /process/remembered-folder — forgets the folder remembered for a sender.
pub async fn forget_remembered_folder(
    state: Data<DashboardState>,
    query: web::Query<ForgetFolderParams>,
) -> Result<impl Responder, ApiError> {
    let account_id = validate_account_exists(&query.account_id, &state).await?;
    let forgotten = state
        .cache_service
        .forget_folder(&account_id, &query.sender)
        .await
        .map_err(cache_failure)?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "forgotten": forgotten })))
}

#[derive(Debug, Deserialize)]
pub struct FollowUpsParams {
    kind: FollowUpKind,
}

/// GET /follow-ups/{id} — one entry of a list, and where the mail it came from
/// is now. `mail` is null when the mail is not in this computer's copy.
pub async fn get_follow_up(
    state: Data<DashboardState>,
    path: web::Path<i64>,
) -> Result<impl Responder, ApiError> {
    let cache = &state.cache_service;
    let entry = cache
        .follow_up(*path)
        .await
        .map_err(cache_failure)?
        .ok_or_else(|| ApiError::NotFound("There is no such entry.".to_string()))?;
    let mail = cache
        .mail_of_follow_up(&entry)
        .await
        .map_err(cache_failure)?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "entry": entry, "mail": mail })))
}

/// GET /follow-ups?kind=waiting|task — one of the two lists, open entries first.
pub async fn get_follow_ups(
    state: Data<DashboardState>,
    query: web::Query<FollowUpsParams>,
) -> Result<impl Responder, ApiError> {
    let entries = state
        .cache_service
        .follow_ups(query.kind)
        .await
        .map_err(cache_failure)?;
    Ok(HttpResponse::Ok().json(entries))
}

#[derive(Debug, Deserialize)]
pub struct FollowUpDoneRequest {
    done: bool,
}

/// POST /follow-ups/{id}/done — ticks an entry off, or with `done` false puts it back.
pub async fn set_follow_up_done(
    state: Data<DashboardState>,
    path: web::Path<i64>,
    body: web::Json<FollowUpDoneRequest>,
) -> Result<impl Responder, ApiError> {
    let id = path.into_inner();
    let found = state
        .cache_service
        .set_follow_up_done(id, body.done)
        .await
        .map_err(cache_failure)?;
    if !found {
        return Err(ApiError::NotFound(format!("There is no entry {id}.")));
    }
    mirror_in_background(&state);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "id": id, "done": body.done })))
}
