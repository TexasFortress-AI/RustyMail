// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Unit tests for RustyMail
// This module organizes all unit tests

pub mod api_key_source_tests;
pub mod api_key_tests;
pub mod config;
pub mod dashboard_model_defaults_tests;
pub mod dashboard_static_site_tests;
pub mod imap;
pub mod model_serve_provider_tests;
pub mod targeted_expunge_tests;
pub mod transport;
// pub mod dashboard_client_management; // Disabled
pub mod dashboard_config;
// pub mod dashboard_events; // Disabled
// pub mod dashboard_health; // Disabled
// pub mod nlp_processor_tests; // Disabled
// pub mod dashboard_api_handlers; // Disabled
// pub mod dashboard_sse_streaming; // Disabled
pub mod account_connect_tests;
pub mod account_service_tests;
pub mod ai_local_only_tests;
pub mod ai_service_tests;
pub mod ai_text_tests;
pub mod attachment_content_reply_tests;
pub mod attachment_presence_tests;
pub mod attachment_tests;
pub mod backoff_tests;
pub mod cache_flags_tests;
pub mod cache_prune_tests;
pub mod cache_service_tests;
pub mod chat_closing_tests;
pub mod chat_tool_gate_tests;
pub mod child_reaper_tests;
pub mod compose_message_tests;
pub mod dashboard_client_count_tests;
pub mod folder_paths_tests;
pub mod hardcoded_detection;
pub mod health_readiness_tests;
pub mod health_resources_tests;
pub mod mail_provider_tests;
pub mod mail_search_tests;
pub mod mail_store_usage_tests;
pub mod mcp_tool_list_tests; // The low-level and high-level MCP tool lists
pub mod mcp_uids_schema_tests;
pub mod message_id_tests;
pub mod new_tools_tests;
pub mod no_hollow_tests;
pub mod oauth_tests;
pub mod process_tests;
pub mod smtp_service_tests;
pub mod special_folders_tests;
pub mod sqlite_pool_tests;
pub mod sync_binary_tests;
pub mod todo_mirror_tests;
pub mod todo_tooling_stand_in;
pub mod tool_policy_tests;
pub mod triage_auth_servers_tests;
pub mod triage_codes_tests;
pub mod triage_counterparty_tests;
pub mod triage_decision_tests;
pub mod triage_first_run_tests;
pub mod triage_guards_tests;
pub mod triage_injection_tests;
pub mod triage_lists_tests;
pub mod triage_model_tests;
pub mod triage_pinned_tests;
pub mod triage_plan_tests;
pub mod triage_report_tests;
pub mod triage_rules_tests;
pub mod triage_second_pass_tests;
pub mod triage_sender_auth_tests;
pub mod triage_spam_apply_tests;
pub mod triage_spam_tag_tests;
pub mod triage_store_tests;
pub mod triage_subject_rules_tests;
pub mod untrusted_tests;
pub mod wire_flag_tests; // Ready only while the cache database answers // One composer for sends and drafts: From name, Message-ID, reply headers
