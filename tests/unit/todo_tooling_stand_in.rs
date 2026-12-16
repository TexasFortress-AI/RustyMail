// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A stand-in for Todo Tooling's MCP endpoint that answers as the real one was
//! seen to, kept in this process. No test talks to the real Todo Tooling.

use actix_web::{web, App, HttpRequest, HttpResponse, HttpServer};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "made-up-token";
pub const SESSION: &str = "session-7";
const TOOLS: [&str; 4] = ["capture", "list_inbox", "get_task", "complete_task"];
const SECOND_PAGE: &str = "page-2";

/// A card as Todo Tooling answers it, open or completed.
pub fn answered_card(id: &str, title: &str, is_done: bool) -> Value {
    json!({
        "id": id, "title": title, "notes": "", "project": null, "tags": [], "in_inbox": true,
        "status": if is_done { "completed" } else { "open" }, "flagged": false,
        "due": "2026-12-20", "planned": null, "defer": null,
        "completed_at": if is_done { json!("2026-12-10T04:42:10.667+00:00") } else { Value::Null },
        "created_at": "2026-12-10T04:42:04.308832+00:00",
    })
}

/// What the stand-in endpoint saw: each request's method, tool, arguments and headers.
#[derive(Default)]
pub struct Seen {
    pub requests: Vec<(String, Value, Option<String>, Option<String>)>,
    /// Answer the next tool call with 404, as a server that dropped the session does.
    pub drop_session_once: bool,
    /// A tool this endpoint does not have, as another kind of server would not.
    pub without_tool: Option<&'static str>,
}

async fn stand_in(
    request: HttpRequest,
    body: web::Json<Value>,
    seen: web::Data<Mutex<Seen>>,
) -> HttpResponse {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    if header("Authorization").as_deref() != Some(&format!("Bearer {TOKEN}")) {
        return HttpResponse::Unauthorized().finish();
    }
    let method = body["method"].as_str().unwrap_or_default().to_string();
    let mut seen = seen.lock().unwrap();
    seen.requests.push((
        method.clone(),
        body["params"].clone(),
        header("Mcp-Session-Id"),
        header("MCP-Protocol-Version"),
    ));
    let answer = |result: Value| json!({"jsonrpc": "2.0", "id": body["id"], "result": result});
    let tool_answer =
        |card: Value| answer(json!({"content": [{"type": "text", "text": card.to_string()}]}));
    match method.as_str() {
        "initialize" => HttpResponse::Ok()
            .insert_header(("Mcp-Session-Id", SESSION))
            .json(answer(json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}}))),
        "notifications/initialized" => HttpResponse::Accepted().finish(),
        // The tool list comes in two pages, as a long one does.
        "tools/list" => {
            let offered: Vec<Value> = TOOLS
                .iter()
                .filter(|tool| seen.without_tool != Some(**tool))
                .map(|tool| json!({ "name": tool }))
                .collect();
            let page = match body["params"]["cursor"].as_str() {
                None => json!({ "tools": offered[..1], "nextCursor": SECOND_PAGE }),
                Some(_) => json!({ "tools": offered[1..] }),
            };
            HttpResponse::Ok().json(answer(page))
        }
        "tools/call" if seen.drop_session_once => {
            seen.drop_session_once = false;
            HttpResponse::NotFound().finish()
        }
        "tools/call" => match body["params"]["name"].as_str().unwrap_or_default() {
            // Answered as an event stream, the other form the protocol allows.
            "capture" => HttpResponse::Ok().content_type("text/event-stream").body(format!(
                "event: message\ndata: {}\n\n",
                tool_answer(answered_card("card-1", body["params"]["arguments"]["title"].as_str().unwrap(), false))
            )),
            "get_task" if body["params"]["arguments"]["id"] == "missing" => HttpResponse::Ok().json(answer(
                json!({"isError": true, "content": [{"type": "text", "text": "No such task"}]}),
            )),
            "get_task" => HttpResponse::Ok().json(tool_answer(answered_card("card-1", "Renamed there", false))),
            "complete_task" => HttpResponse::Ok().json(answer(json!({
                "content": [{"type": "text", "text": "done"}],
                "structuredContent": answered_card("card-1", "Renamed there", body["params"]["arguments"]["completed"] == true),
            }))),
            _ => HttpResponse::Ok().json(json!({"jsonrpc": "2.0", "id": body["id"], "error": {"code": -32602, "message": "Unknown tool"}})),
        },
        _ => HttpResponse::BadRequest().finish(),
    }
}

pub async fn with_stand_in() -> (
    String,
    Arc<web::Data<Mutex<Seen>>>,
    actix_web::dev::ServerHandle,
) {
    let seen = web::Data::new(Mutex::new(Seen::default()));
    let shared = seen.clone();
    let server = HttpServer::new(move || {
        App::new()
            .app_data(shared.clone())
            .route("/mcp", web::post().to(stand_in))
    })
    .bind(("127.0.0.1", 0))
    .unwrap();
    let url = format!("http://127.0.0.1:{}/mcp", server.addrs()[0].port());
    let running = server.run();
    let handle = running.handle();
    actix_web::rt::spawn(running);
    (url, Arc::new(seen), handle)
}
