// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The MCP tool lists the server publishes: the low-level and high-level sets
//! have well-formed, unique entries, and every high-level browsing tool exists
//! in the low-level set.

use serial_test::serial;
use std::collections::HashSet;

#[serial]
#[test]
fn test_low_level_tools_jsonrpc_format() {
    let tools = rustymail::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();
    assert_eq!(
        tools.len(),
        37,
        "Should have 37 low-level tools, found {}",
        tools.len()
    );
}

#[serial]
#[test]
fn test_low_level_tools_have_required_fields() {
    let tools = rustymail::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();

    for tool in &tools {
        let name = tool.get("name").and_then(|v| v.as_str());
        assert!(name.is_some(), "Tool missing 'name' field: {:?}", tool);

        let desc = tool.get("description").and_then(|v| v.as_str());
        assert!(
            desc.is_some(),
            "Tool '{}' missing 'description'",
            name.unwrap_or("?")
        );
        assert!(
            !desc.unwrap().is_empty(),
            "Tool '{}' has empty description",
            name.unwrap_or("?")
        );

        let schema = tool.get("inputSchema");
        assert!(
            schema.is_some(),
            "Tool '{}' missing 'inputSchema'",
            name.unwrap_or("?")
        );
        assert!(
            schema.unwrap().is_object(),
            "Tool '{}' inputSchema is not an object",
            name.unwrap_or("?")
        );
    }
}

#[serial]
#[test]
fn test_low_level_tools_no_duplicates() {
    let tools = rustymail::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();
    let mut seen = HashSet::new();
    for tool in &tools {
        let name = tool
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        assert!(
            seen.insert(name.to_string()),
            "Duplicate low-level tool: {}",
            name
        );
    }
}

#[serial]
#[test]
fn test_low_level_tools_input_schema_has_properties() {
    let tools = rustymail::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();

    for tool in &tools {
        let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("?");
        let schema = tool.get("inputSchema").unwrap();

        // Every inputSchema should declare type: "object"
        let schema_type = schema.get("type").and_then(|v| v.as_str());
        assert_eq!(
            schema_type,
            Some("object"),
            "Tool '{}' inputSchema type should be 'object'",
            name
        );

        // Every inputSchema should have a properties field
        assert!(
            schema.get("properties").is_some(),
            "Tool '{}' inputSchema missing 'properties'",
            name
        );
    }
}

#[serial]
#[test]
fn test_high_level_tools_jsonrpc_format() {
    let tools =
        rustymail::dashboard::api::high_level_tools::get_mcp_high_level_tools_jsonrpc_format();
    assert_eq!(
        tools.len(),
        21,
        "Should have 21 high-level tools, found {}",
        tools.len()
    );
}

#[serial]
#[test]
fn test_high_level_tools_have_required_fields() {
    let tools =
        rustymail::dashboard::api::high_level_tools::get_mcp_high_level_tools_jsonrpc_format();

    for tool in &tools {
        let name = tool.get("name").and_then(|v| v.as_str());
        assert!(name.is_some(), "High-level tool missing 'name': {:?}", tool);

        let desc = tool.get("description").and_then(|v| v.as_str());
        assert!(
            desc.is_some(),
            "High-level tool '{}' missing 'description'",
            name.unwrap_or("?")
        );

        let schema = tool.get("inputSchema");
        assert!(
            schema.is_some(),
            "High-level tool '{}' missing 'inputSchema'",
            name.unwrap_or("?")
        );
    }
}

#[serial]
#[test]
fn test_high_level_tools_no_duplicates() {
    let tools =
        rustymail::dashboard::api::high_level_tools::get_mcp_high_level_tools_jsonrpc_format();
    let mut seen = HashSet::new();
    for tool in &tools {
        let name = tool
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        assert!(
            seen.insert(name.to_string()),
            "Duplicate high-level tool: {}",
            name
        );
    }
}

#[serial]
#[test]
fn test_high_level_contains_expected_categories() {
    let tools =
        rustymail::dashboard::api::high_level_tools::get_mcp_high_level_tools_jsonrpc_format();
    let names: HashSet<String> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect();

    // Agentic tools
    assert!(
        names.contains("process_email_instructions"),
        "Missing agentic tool"
    );
    assert!(names.contains("draft_reply"), "Missing draft_reply");
    assert!(names.contains("draft_email"), "Missing draft_email");

    // Discovery tools (original)
    assert!(names.contains("list_accounts"), "Missing list_accounts");
    assert!(
        names.contains("list_folders_hierarchical"),
        "Missing list_folders_hierarchical"
    );
    assert!(
        names.contains("list_cached_emails"),
        "Missing list_cached_emails"
    );
    assert!(
        names.contains("get_email_by_uid"),
        "Missing get_email_by_uid"
    );
    assert!(
        names.contains("search_cached_emails"),
        "Missing search_cached_emails"
    );
    assert!(
        names.contains("get_folder_stats"),
        "Missing get_folder_stats"
    );

    // Enhanced discovery tools (newly added)
    assert!(
        names.contains("get_email_synopsis"),
        "Missing get_email_synopsis"
    );
    assert!(
        names.contains("get_email_thread"),
        "Missing get_email_thread"
    );
    assert!(
        names.contains("search_by_domain"),
        "Missing search_by_domain"
    );
    assert!(
        names.contains("list_emails_by_flag"),
        "Missing list_emails_by_flag"
    );
    assert!(
        names.contains("get_address_report"),
        "Missing get_address_report"
    );
    assert!(names.contains("sync_emails"), "Missing sync_emails");

    // Configuration tools
    assert!(
        names.contains("get_model_configurations"),
        "Missing get_model_configurations"
    );
    assert!(
        names.contains("set_tool_calling_model"),
        "Missing set_tool_calling_model"
    );
    assert!(
        names.contains("set_drafting_model"),
        "Missing set_drafting_model"
    );

    // Job management tools
    assert!(names.contains("list_jobs"), "Missing list_jobs");
    assert!(names.contains("get_job_status"), "Missing get_job_status");
    assert!(names.contains("cancel_job"), "Missing cancel_job");
}

#[serial]
#[test]
fn test_high_level_browsing_tools_exist_in_low_level() {
    // High-level browsing tools that delegate to execute_mcp_tool_inner must exist in low-level
    let low_level = rustymail::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();
    let low_level_names: HashSet<String> = low_level
        .iter()
        .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect();

    let delegated_tools = vec![
        "list_accounts",
        "list_folders_hierarchical",
        "list_cached_emails",
        "get_email_by_uid",
        "search_cached_emails",
        "get_folder_stats",
        "get_email_synopsis",
        "get_email_thread",
        "search_by_domain",
        "list_emails_by_flag",
        "get_address_report",
        "sync_emails",
    ];

    for tool_name in &delegated_tools {
        assert!(
            low_level_names.contains(*tool_name),
            "High-level delegated tool '{}' must exist in low-level tools",
            tool_name
        );
    }
}
