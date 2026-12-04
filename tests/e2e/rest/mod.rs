// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// tests/rest_e2e_test.rs
// End-to-End tests for the REST API adapter.
// Requires a compiled rustymail binary and a running IMAP server with credentials in .env.
// Run with: cargo test --test rest_e2e_test --features integration_tests

use dotenvy::dotenv;
use rand;
use reqwest::{Client, StatusCode};
use rustymail::imap::types::{Email, MailboxInfo};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command as TokioCommand;

mod error_cases;
mod fetch_and_move_steps;
mod folder_steps;
mod message_steps;

use error_cases::*;
use fetch_and_move_steps::*;
use folder_steps::*;
use message_steps::*;

const BASE_URL: &str = "http://127.0.0.1:8080/api/v1";
const TEST_FOLDER_A_BASE: &str = "TestingBoxA";
const TEST_FOLDER_B_BASE: &str = "TestingBoxB";

// Restore unique_id function
fn unique_id(prefix: &str) -> String {
    format!(
        "{}{}_{}",
        prefix,
        chrono::Utc::now().timestamp_millis(),
        rand::random::<u32>() // Add randomness
    )
}

// Helper function to find the binary and load env vars
fn setup_environment() -> (PathBuf, HashMap<String, String>) {
    let mut target_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    target_dir.push("target");
    target_dir.push(if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    });
    let executable_name = "rustymail-server";
    let executable_path = target_dir.join(executable_name);
    assert!(
        executable_path.exists(),
        "Server executable not found at {:?}. Build first.",
        executable_path
    );

    println!("Loading .env file...");
    dotenv().ok();

    println!("Verifying environment variables...");
    let mut env_vars = HashMap::new();
    for (key, value) in std::env::vars() {
        if key.starts_with("IMAP_") || key == "RUST_LOG" || key == "RUST_BACKTRACE" {
            if key == "IMAP_PASS" {
                println!("Setting {}=<redacted>", key);
            } else {
                println!("Setting {}={}", key, value);
            }
            env_vars.insert(key, value);
        }
    }
    assert!(env_vars.contains_key("IMAP_HOST"), "IMAP_HOST not set");
    assert!(env_vars.contains_key("IMAP_PORT"), "IMAP_PORT not set");
    assert!(env_vars.contains_key("IMAP_USER"), "IMAP_USER not set");
    assert!(env_vars.contains_key("IMAP_PASS"), "IMAP_PASS not set");

    println!("Collected Environment Variables for Server Process:");
    for (key, value) in &env_vars {
        if key == "IMAP_PASS" {
            println!("  {}=<redacted>", key);
        } else {
            println!("  {}={}", key, value);
        }
    }
    (executable_path, env_vars)
}

// Structure to manage the server process
struct TestServer {
    process: Option<tokio::process::Child>,
    _stdout_task: tokio::task::JoinHandle<()>,
    _stderr_task: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn new() -> Self {
        println!("Checking if port 8080 is available...");
        if std::net::TcpListener::bind("127.0.0.1:8080").is_err() {
            println!("Port 8080 is already in use. Attempting to kill existing process...");
            let _ = Command::new("sh")
                .arg("-c")
                .arg("lsof -t -i:8080 | xargs -r kill -9")
                .output();
            tokio::time::sleep(Duration::from_secs(1)).await;
            if std::net::TcpListener::bind("127.0.0.1:8080").is_err() {
                panic!("Test setup failed: Port 8080 is still in use after attempting kill.");
            }
            println!("Port 8080 cleared.");
        } else {
            println!("Port 8080 is available.");
        }

        println!("TestServer::new - Before cargo build");
        println!("Building rustymail binary...");
        let build_status = Command::new("cargo")
            .arg("build")
            .arg("--bin")
            .arg("rustymail-server")
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .status()
            .expect("Failed to execute cargo build");
        assert!(build_status.success(), "Build failed");
        println!("Build successful.");
        println!("TestServer::new - After cargo build");

        let (executable_path, env_vars) = setup_environment();
        println!(
            "Starting rustymail server process from {:?}...",
            executable_path
        );

        let mut command = TokioCommand::new(executable_path);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        for (key, value) in env_vars {
            if key.starts_with("IMAP_") || key == "RUST_LOG" || key == "RUST_BACKTRACE" {
                command.env(&key, value);
            }
        }

        // /api/v1 is off by default; this suite exercises it.
        command.env(rustymail::api::rest::REST_API_V1_ENABLED_ENV, "true");

        let mut child = command.spawn().expect("Failed to spawn server process");
        let pid = child.id().expect("Server process should have a PID");
        println!("Server process started (PID: {})", pid);

        let stdout = child.stdout.take().expect("Failed to capture stdout");
        let stderr = child.stderr.take().expect("Failed to capture stderr");

        let stdout_task = tokio::spawn(async move {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            while let Some(line) = lines.next_line().await.expect("Failed to read stdout") {
                println!("Server stdout [{}]: {}", pid, line);
            }
        });
        let stderr_task = tokio::spawn(async move {
            let reader = BufReader::new(stderr);
            let mut lines = reader.lines();
            while let Some(line) = lines.next_line().await.expect("Failed to read stderr") {
                println!("Server stderr [{}]: {}", pid, line);
            }
        });

        let server = TestServer {
            process: Some(child),
            _stdout_task: stdout_task,
            _stderr_task: stderr_task,
        };

        println!("Waiting initial delay for server startup...");
        tokio::time::sleep(Duration::from_secs(2)).await;
        println!("Beginning health check polling...");
        let client = Client::new();
        let start_time = std::time::Instant::now();
        let timeout = Duration::from_secs(30);
        while start_time.elapsed() < timeout {
            println!("Attempting health check via helper function...");
            if test_health_check(&client).await {
                println!("Server is ready! Health check passed.");
                return server;
            } else {
                println!("Health check failed or server not ready yet.");
            }
            println!("Waiting 500ms before next health check attempt...");
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!(
            "Server failed to become ready within {} seconds",
            timeout.as_secs()
        );
    }

    async fn shutdown(&mut self) {
        println!("--- Shutting down TestServer ---");
        if let Some(mut child) = self.process.take() {
            println!("Attempting to terminate server process...");
            match child.kill().await {
                Ok(_) => println!("Server process kill signal sent."),
                Err(e) => println!("Failed to kill server process: {}", e),
            }
            match tokio::time::timeout(Duration::from_secs(5), child.wait()).await {
                Ok(Ok(status)) => println!("Server process exited with status: {}", status),
                Ok(Err(e)) => println!("Error waiting for server process exit: {}", e),
                Err(_) => println!("Timeout waiting for server process exit."),
            }
        } else {
            println!("Server process already gone.");
        }
        println!("--- TestServer shutdown complete ---");
    }
}

// Implement Drop to ensure shutdown is called even on panic
impl Drop for TestServer {
    fn drop(&mut self) {
        // Only attempt shutdown if a process exists
        if self.process.is_some() {
            println!("TestServer drop: Shutting down server process...");
            // Create a new Runtime to run the async shutdown method in a sync context
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("Failed to build Tokio runtime for TestServer Drop");

            rt.block_on(self.shutdown());
            println!("TestServer drop: Shutdown finished.");
        }
    }
}

// Helper function for health check
async fn test_health_check(client: &Client) -> bool {
    let health_url = format!("{}/health", BASE_URL);
    match client.get(&health_url).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                println!("Health check successful: Status {}", resp.status());
                true
            } else {
                println!("Health check failed: Status {}", resp.status());
                false
            }
        }
        Err(e) => {
            if e.is_connect() {
                println!("Health check connection refused.");
            } else {
                println!("Health check request failed: {:?}", e);
            }
            false
        }
    }
}

#[tokio::test]
#[ignore = "spawns live server; run manually with --ignored"]
async fn run_rest_e2e_tests() {
    println!("--- Starting REST E2E Test Suite ---");
    let mut server = TestServer::new().await;
    let client = Client::new();

    let test_run_id = unique_id("testrun");
    let folder_a = format!("{}{}", TEST_FOLDER_A_BASE, test_run_id);
    let folder_b = format!("{}{}", TEST_FOLDER_B_BASE, test_run_id);
    let renamed_folder_a = format!("{}{}_Renamed", TEST_FOLDER_A_BASE, test_run_id);
    println!("Using folder A: {}, folder B: {}", folder_a, folder_b);

    // Run the steps in a task so a failed assertion cannot skip folder cleanup.
    let outcome = tokio::spawn(run_rest_e2e_steps(
        client.clone(),
        folder_a.clone(),
        folder_b.clone(),
        renamed_folder_a.clone(),
    ))
    .await;

    // Always remove this run's folders. After a successful run step 13 already
    // deleted them, so "not found" responses here are expected.
    for folder in [&folder_a, &renamed_folder_a, &folder_b] {
        delete_folder_if_present(&client, folder).await;
    }

    // --- Shutdown Server ---
    server.shutdown().await;
    if let Err(join_error) = outcome {
        std::panic::resume_unwind(join_error.into_panic());
    }
    println!("--- REST E2E Test Suite Finished ---");
}

async fn run_rest_e2e_steps(
    client: Client,
    folder_a: String,
    folder_b: String,
    renamed_folder_a: String,
) {
    // --- Execute Test Steps Sequentially ---
    println!("Step 1: Listing initial folders...");
    test_e2e_list_folders(&client).await;

    println!("Step 2: Creating test folder A ({}) ...", folder_a);
    test_e2e_create_folder(&client, &folder_a).await;

    println!("Step 3: Appending emails...");
    let subject1 = unique_id("Subject 1 ");
    let subject2 = unique_id("Subject 2 ");
    let uid1 = test_e2e_append_email(&client, &folder_a, &subject1).await;
    let uid2 = test_e2e_append_email(&client, &folder_a, &subject2).await;
    println!("Appended emails with UIDs: {}, {}", uid1, uid2);
    assert!(
        uid1 > 0 && uid2 > 0 && uid1 != uid2,
        "Append email failed or returned invalid UIDs"
    );

    println!("Step 4: Searching email...");
    test_e2e_search_emails(&client, &folder_a, &subject1, uid1).await;

    println!("Step 5: Fetching email...");
    test_e2e_fetch_emails(
        &client,
        &folder_a,
        vec![uid1, uid2],
        vec![subject1.clone(), subject2.clone()],
    )
    .await;

    println!("Step 6: Flag operations...");
    test_e2e_flags_operations(&client).await;

    println!("Step 7: Creating test folder B ({}) ...", folder_b);
    test_e2e_create_folder(&client, &folder_b).await;

    println!("Step 8: Moving email...");
    test_e2e_move_email(&client, &folder_a, &folder_b, uid1, &subject1).await;

    println!("Step 9: Verifying email moved...");
    test_e2e_verify_email_absence(&client, &folder_a, uid1).await;
    test_e2e_verify_email_presence(&client, &folder_b, uid1, &subject1).await;

    println!("Step 10: Renaming folder A (now empty) to something else...");
    test_e2e_rename_folder(&client, &folder_a, &renamed_folder_a).await;

    println!("Step 11: Selecting folder B...");
    test_e2e_select_folder(&client, &folder_b).await;

    println!("Step 12: Testing error cases...");
    test_e2e_fetch_non_existent_folder(&client).await;
    test_e2e_fetch_non_existent_uid(&client).await;
    test_e2e_move_invalid_uid(&client).await;
    test_e2e_move_invalid_destination(&client).await;

    println!("Step 13: Cleaning up folders...");
    test_e2e_delete_folder(&client, &renamed_folder_a).await;
    test_e2e_delete_folder(&client, &folder_b).await;
}

/// Teardown-only folder removal: never panics, ignores folders that are already gone.
async fn delete_folder_if_present(client: &Client, folder_name: &str) {
    let inbox_url = format!(
        "{}/folders/{}/select",
        BASE_URL,
        urlencoding::encode("INBOX")
    );
    let _ = client.post(&inbox_url).send().await;
    let delete_url = format!("{}/folders/{}", BASE_URL, urlencoding::encode(folder_name));
    match client.delete(&delete_url).send().await {
        Ok(resp) => println!("Teardown delete '{}': {}", folder_name, resp.status()),
        Err(e) => println!("Teardown delete '{}' failed: {}", folder_name, e),
    }
}
