// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! REST end-to-end steps: errors for missing folders and UIDs and invalid moves.

use super::*;

pub(super) async fn test_e2e_fetch_non_existent_folder(client: &Client) {
    println!("--- Running E2E Error Case: Fetch Non-Existent Folder ---");
    let folder_name = format!("NonExistentFolder_{}", unique_id(""));
    let encoded_folder = urlencoding::encode(&folder_name);

    // Try to Select (should fail)
    let select_url = format!("{}/folders/{}/select", BASE_URL, encoded_folder);
    println!(
        "Attempting to select non-existent folder: POST {}",
        select_url
    );
    let select_resp = client
        .post(&select_url)
        .send()
        .await
        .expect("Select request should not fail network-wise");
    println!("Select response status: {}", select_resp.status());
    assert_eq!(
        select_resp.status(),
        StatusCode::NOT_FOUND,
        "Selecting non-existent folder should return 404"
    );

    // Try to Fetch (should also fail)
    let fetch_url = format!(
        "{}/folders/{}/emails/fetch?uids=1&body=false",
        BASE_URL, encoded_folder
    );
    println!(
        "Attempting to fetch from non-existent folder: GET {}",
        fetch_url
    );
    let fetch_resp = client
        .get(&fetch_url)
        .send()
        .await
        .expect("Fetch request should not fail network-wise");
    println!("Fetch response status: {}", fetch_resp.status());
    assert_eq!(
        fetch_resp.status(),
        StatusCode::NOT_FOUND,
        "Fetching from non-existent folder should return 404"
    );

    println!("--- Completed E2E Error Case: Fetch Non-Existent Folder ---");
}

pub(super) async fn test_e2e_fetch_non_existent_uid(client: &Client) {
    println!("--- Running E2E Error Case: Fetch Non-Existent UID ---");
    let folder_name = "INBOX"; // Use a known valid folder
    let encoded_folder = urlencoding::encode(folder_name);
    let non_existent_uid = u32::MAX; // A UID highly unlikely to exist

    // Select INBOX first
    let select_url = format!("{}/folders/{}/select", BASE_URL, encoded_folder);
    println!("Selecting folder '{}'...", folder_name);
    let select_resp = client
        .post(&select_url)
        .send()
        .await
        .expect("Select INBOX failed");
    assert_eq!(
        select_resp.status(),
        StatusCode::OK,
        "Failed to select INBOX"
    );

    // Attempt to fetch the non-existent UID
    let fetch_url = format!(
        "{}/folders/{}/emails/fetch?uids={}&body=false",
        BASE_URL, encoded_folder, non_existent_uid
    );
    println!("Attempting to fetch non-existent UID: GET {}", fetch_url);
    let fetch_resp = client
        .get(&fetch_url)
        .send()
        .await
        .expect("Fetch request failed");

    // Expect 200 OK, but the result array should be empty or not contain the UID
    assert_eq!(
        fetch_resp.status(),
        StatusCode::OK,
        "Fetching non-existent UID request failed"
    );
    let emails: Vec<Email> = fetch_resp
        .json()
        .await
        .expect("Failed to parse fetch response");
    assert!(
        emails.is_empty(),
        "Fetching non-existent UID should return an empty array, but got {:?}",
        emails
    );

    println!("--- Completed E2E Error Case: Fetch Non-Existent UID ---");
}

pub(super) async fn test_e2e_move_invalid_uid(client: &Client) {
    println!("--- Running E2E Error Case: Move Invalid UID ---");
    let source_folder = "INBOX"; // Assumed to exist and be selected
    let target_folder = format!("MoveInvalidTarget_{}", unique_id(""));
    let _encoded_target = urlencoding::encode(&target_folder);
    let invalid_uid = u32::MAX;

    // 1. Create the target folder first so the destination exists
    test_e2e_create_folder(client, &target_folder).await;

    // 2. Select source folder
    let encoded_source = urlencoding::encode(source_folder);
    let select_url = format!("{}/folders/{}/select", BASE_URL, encoded_source);
    println!("Selecting source folder '{}'...", source_folder);
    let select_resp = client
        .post(&select_url)
        .send()
        .await
        .expect("Select INBOX failed");
    assert_eq!(
        select_resp.status(),
        StatusCode::OK,
        "Failed to select INBOX"
    );

    // 3. Attempt to move the invalid UID
    println!(
        "Attempting to move invalid UID {} to '{}'...",
        invalid_uid, target_folder
    );
    let move_url = format!("{}/emails/move", BASE_URL);
    let move_payload = json!({
        "uids": [invalid_uid],
        "destination_folder": target_folder
    });
    let move_resp = client
        .post(&move_url)
        .json(&move_payload)
        .send()
        .await
        .expect("Move request failed");

    // Expect 404 Not Found because the source UID doesn't exist
    assert_eq!(
        move_resp.status(),
        StatusCode::NOT_FOUND,
        "Moving invalid UID should return 404"
    );

    // 4. Cleanup: Delete the target folder
    test_e2e_delete_folder(client, &target_folder).await; // Use restored helper

    println!("--- Completed E2E Error Case: Move Invalid UID ---");
}

pub(super) async fn test_e2e_move_invalid_destination(client: &Client) {
    println!("--- Running E2E Error Case: Move Invalid Destination ---");
    let source_folder = "INBOX";
    let encoded_source = urlencoding::encode(source_folder);
    let invalid_dest_folder = format!("InvalidDest_{}", unique_id(""));

    // 1. Select source folder
    let select_url = format!("{}/folders/{}/select", BASE_URL, encoded_source);
    println!("Selecting source folder '{}'...", source_folder);
    let select_resp = client
        .post(&select_url)
        .send()
        .await
        .expect("Select INBOX failed");
    assert_eq!(
        select_resp.status(),
        StatusCode::OK,
        "Failed to select INBOX"
    );

    // 2. Find a valid UID in the source folder
    println!("Searching for a valid UID in '{}'...", source_folder);
    let search_url = format!(
        "{}/folders/{}/emails/search?criteria=All",
        BASE_URL, encoded_source
    );
    let search_resp = client
        .get(&search_url)
        .send()
        .await
        .expect("Search ALL request failed");
    assert_eq!(search_resp.status(), StatusCode::OK, "Search ALL failed");
    let uids: Vec<u32> = search_resp
        .json()
        .await
        .expect("Failed to parse search response");
    assert!(
        !uids.is_empty(),
        "Source folder '{}' should contain emails for move test",
        source_folder
    );
    let valid_uid = *uids.first().unwrap();
    println!("Found valid UID: {}", valid_uid);

    // 3. Attempt to move the valid UID to the non-existent destination
    println!(
        "Attempting to move UID {} to invalid destination '{}'...",
        valid_uid, invalid_dest_folder
    );
    let move_url = format!("{}/emails/move", BASE_URL);
    let move_payload = json!({
        "uids": [valid_uid],
        "destination_folder": invalid_dest_folder
    });
    let move_resp = client
        .post(&move_url)
        .json(&move_payload)
        .send()
        .await
        .expect("Move request failed");

    // Expect 404 Not Found because the destination folder doesn't exist
    assert_eq!(
        move_resp.status(),
        StatusCode::NOT_FOUND,
        "Moving to invalid destination should return 404"
    );

    println!("--- Completed E2E Error Case: Move Invalid Destination ---");
}
