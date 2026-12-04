// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Claude Desktop path, end to end: the real stdio binaries, started the
//! way an MCP client starts them, talking to the real /mcp routes.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{App, HttpServer};
use serde_json::{json, Value};
use serial_test::serial;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};

/// One JSON-RPC exchange over the binary's stdin and stdout.
async fn exchange(
    stdin: &mut ChildStdin,
    stdout: &mut BufReader<ChildStdout>,
    message: Value,
) -> Value {
    stdin
        .write_all(format!("{}\n", message).as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();
    let mut line = String::new();
    stdout.read_line(&mut line).await.unwrap();
    serde_json::from_str(&line).expect("the binary answers with one JSON line")
}

/// Starts `binary` against `backend_url`, then runs initialize, tools/list and
/// a list_accounts call. Returns the number of tools listed.
async fn run_desktop_session(binary: &str, backend_url: &str) -> usize {
    let mut child = Command::new(binary)
        .env("MCP_BACKEND_URL", backend_url)
        .env(
            "RUSTYMAIL_API_KEY",
            std::env::var("RUSTYMAIL_API_KEY").unwrap(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    let init = exchange(
        &mut stdin,
        &mut stdout,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "roundtrip-test", "version": "1"}}}),
    )
    .await;
    assert!(
        init.get("result").is_some(),
        "{}: initialize: {}",
        binary,
        init
    );

    let tools = exchange(
        &mut stdin,
        &mut stdout,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
    )
    .await;
    let count = tools["result"]["tools"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);

    let call = exchange(
        &mut stdin,
        &mut stdout,
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
               "params": {"name": "list_accounts", "arguments": {}}}),
    )
    .await;
    assert!(
        call.get("result").is_some(),
        "{}: tools/call: {}",
        binary,
        call
    );
    assert_ne!(
        call["result"]["isError"],
        json!(true),
        "{}: tools/call: {}",
        binary,
        call
    );

    drop(stdin); // EOF ends the proxy
    child.wait().await.unwrap();
    count
}

#[actix_web::test]
#[serial]
async fn the_stdio_binaries_reach_the_mcp_routes() {
    setup_test_env();
    let state = create_test_dashboard_state("mcp_stdio_roundtrip").await;
    let server = HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes)
    })
    .bind(("127.0.0.1", 0))
    .unwrap();
    let backend_url = format!("http://127.0.0.1:{}/mcp", server.addrs()[0].port());
    let running = server.run();
    let handle = running.handle();
    actix_web::rt::spawn(running);

    let low_level =
        run_desktop_session(env!("CARGO_BIN_EXE_rustymail-mcp-stdio"), &backend_url).await;
    let high_level = run_desktop_session(
        env!("CARGO_BIN_EXE_rustymail-mcp-stdio-high-level"),
        &backend_url,
    )
    .await;
    assert_eq!(low_level, 37, "tools listed by rustymail-mcp-stdio");
    assert_eq!(
        high_level, 21,
        "tools listed by rustymail-mcp-stdio-high-level"
    );

    handle.stop(true).await;
    cleanup_test_db("mcp_stdio_roundtrip");
}
