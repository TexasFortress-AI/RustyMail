// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! REST end-to-end steps: listing, creating, renaming, selecting and deleting folders.

use super::*;

pub(super) async fn test_e2e_list_folders(client: &Client) {
    println!("--- Running E2E: List Folders ---");
    println!("Testing GET /folders...");
    let url = format!("{}/folders", BASE_URL);
    println!("Sending GET request to {}", url);
    let resp = client
        .get(&url)
        .send()
        .await
        .unwrap_or_else(|e| panic!("Request failed: GET {}: {}", url, e));

    println!("Received response with status: {}", resp.status());
    let body_text = resp
        .text()
        .await
        .unwrap_or_else(|_| "Failed to read response body".to_string());
    println!("Raw response body: {}", body_text);

    let json_body: Result<Value, _> = serde_json::from_str(&body_text);
    assert!(
        json_body.is_ok(),
        "Response body is not valid JSON: {}",
        body_text
    );
    let json_val = json_body.unwrap();

    assert!(json_val.is_array(), "Response JSON is not an array");
    println!("Verified response is an array");

    let folders = json_val.as_array().unwrap();
    let inbox_exists = folders.iter().any(|f| f["name"] == "INBOX");
    assert!(inbox_exists, "INBOX folder not found in list");
    println!("Found folder: INBOX");

    for folder in folders.iter().filter(|f| f["name"] != "INBOX") {
        if let Some(name) = folder.get("name").and_then(|n| n.as_str()) {
            println!("Found folder: {}", name);
        }
    }

    println!("GET /folders test completed successfully");
    println!("--- Completed E2E: List Folders ---");
}

pub(super) async fn test_e2e_create_folder(client: &Client, folder_name: &str) {
    println!(
        "--- Running E2E Helper: Create Folder ({}) ---",
        folder_name
    );
    let _encoded_name = urlencoding::encode(folder_name);
    println!("Using provided folder name: {}", folder_name);

    println!("Attempting to create folder...");
    let create_url = format!("{}/folders", BASE_URL);
    let create_payload = json!({ "name": folder_name });
    let create_resp = client
        .post(&create_url)
        .json(&create_payload)
        .send()
        .await
        .expect("Create folder request failed");
    let create_status = create_resp.status();
    let create_body = create_resp
        .text()
        .await
        .unwrap_or_else(|_| "Failed to read create response body".to_string());
    println!("Create Response Status: {}", create_status);
    println!("Create Response Body: {}", create_body);
    assert_eq!(
        create_status,
        StatusCode::CREATED,
        "Failed to create folder '{}'. Status: {}, Body: {}",
        folder_name,
        create_status,
        create_body
    );
    println!("Folder '{}' creation successful.", folder_name);
    println!(
        "--- Completed E2E Helper: Create Folder ({}) ---",
        folder_name
    );
}

pub(super) async fn test_e2e_rename_folder(client: &Client, old_name: &str, new_name: &str) {
    println!(
        "--- Running E2E Helper: Rename Folder (From: \"{}\", To: \"{}\") ---",
        old_name, new_name
    );
    let old_encoded = urlencoding::encode(old_name);

    println!("Renaming folder...");
    let rename_url = format!("{}/folders/{}", BASE_URL, old_encoded);
    let rename_payload = json!({ "to_name": new_name });
    let rename_resp = client
        .put(&rename_url)
        .json(&rename_payload)
        .send()
        .await
        .expect("Rename folder request failed");
    let rename_status = rename_resp.status();
    let rename_body = rename_resp.text().await.unwrap_or_default();
    println!("Rename Response Status: {}", rename_status);
    println!("Rename Response Body: {}", rename_body);
    assert_eq!(
        rename_status,
        StatusCode::OK,
        "Rename folder failed. Status: {}, Body: {}",
        rename_status,
        rename_body
    );
    println!("Folder rename successful.");

    // Verification is now done by deleting the new name in the main test
    println!("--- Completed E2E Helper: Rename Folder ---");
}

pub(super) async fn test_e2e_select_folder(client: &Client, folder: &str) {
    println!("--- Running E2E: Select Folder ---");
    let encoded_folder = urlencoding::encode(folder);
    println!("Selecting folder: {}", folder);

    let select_url = format!("{}/folders/{}/select", BASE_URL, encoded_folder);
    let select_resp = client
        .post(&select_url)
        .send()
        .await
        .expect("Select folder request failed");
    let select_status = select_resp.status();
    let select_body_bytes = select_resp
        .bytes()
        .await
        .expect("Failed to read select response body");
    let select_body_text = String::from_utf8_lossy(&select_body_bytes);

    println!("Select Response Status: {}", select_status);
    println!("Select Response Body: {}", select_body_text);
    assert_eq!(
        select_status,
        StatusCode::OK,
        "Select folder failed. Status: {}, Body: {}",
        select_status,
        select_body_text
    );

    let mailbox_info_res = serde_json::from_slice::<MailboxInfo>(&select_body_bytes);
    assert!(
        mailbox_info_res.is_ok(),
        "Failed to parse MailboxInfo from select response: {:?}\nBody: {}",
        mailbox_info_res.err(),
        select_body_text
    );
    let mailbox_info = mailbox_info_res.unwrap();
    println!("Parsed MailboxInfo: {:?}", mailbox_info);

    assert!(
        mailbox_info.exists > 0,
        "Mailbox 'exists' count should be greater than 0 for INBOX"
    );
    // Note: flags and permanent_flags fields were removed from MailboxInfo struct
    // assert!(!mailbox_info.flags.is_empty(), "Mailbox flags should not be empty");
    // assert!(mailbox_info.permanent_flags.contains(&"\\*".to_string()) || !mailbox_info.permanent_flags.is_empty(), "Mailbox permanent flags seem invalid");

    println!("Folder selection successful and MailboxInfo parsed.");
    println!("--- Completed E2E: Select Folder ---");
}

pub(super) async fn test_e2e_delete_folder(client: &Client, folder_name: &str) {
    println!(
        "--- Running E2E Helper: Delete Folder ({}) ---",
        folder_name
    );
    let encoded_name = urlencoding::encode(folder_name);

    // Select INBOX first to avoid potential issues deleting the selected folder
    let inbox_encoded = urlencoding::encode("INBOX");
    let select_inbox_url = format!("{}/folders/{}/select", BASE_URL, inbox_encoded);
    let sel_resp = client
        .post(&select_inbox_url)
        .send()
        .await
        .expect("Select INBOX before delete failed");
    if sel_resp.status() != StatusCode::OK {
        println!(
            "Warning: Failed to select INBOX before deleting '{}'. Status: {}",
            folder_name,
            sel_resp.status()
        );
    }

    println!("Attempting to delete folder '{}'...", folder_name);
    let delete_url = format!("{}/folders/{}", BASE_URL, encoded_name); // API uses encoded name in path
    let delete_resp = client
        .delete(&delete_url)
        .send()
        .await
        .expect("Delete folder request failed");
    let delete_status = delete_resp.status();
    let delete_body = delete_resp.text().await.unwrap_or_default();
    println!("Delete Response Status: {}", delete_status);
    println!("Delete Response Body: {}", delete_body);
    assert_eq!(
        delete_status,
        StatusCode::OK,
        "Failed to delete folder '{}'. Status: {}, Body: {}",
        folder_name,
        delete_status,
        delete_body
    );
    println!("Folder deletion successful for '{}'.", folder_name);
    println!(
        "--- Completed E2E Helper: Delete Folder ({}) ---",
        folder_name
    );
}
