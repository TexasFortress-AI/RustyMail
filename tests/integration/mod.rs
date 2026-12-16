// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Integration tests for RustyMail
// This module organizes all integration tests

pub mod agent_tool_gate; // the agent cannot send, delete or move mail
pub mod append_flags; // APPEND sends the flags it is given
pub mod atomic_imap; // AtomicImapOperations move, missing-UID, and rollback against fake IMAP
pub mod autodiscovery_and_oauth; // AutodiscoveryService HTTP/XML fallback and Microsoft OAuth2 routes
pub mod cache_after_move; // Moves and deletes drop the source folder's cached rows
pub mod cache_flag_filter; // Flag names from a tool call are bound, never spliced into SQL
pub mod chatbot_integration; // Email Assistant chatbot MCP client integration tests
pub mod dashboard_accounts; // Account endpoints: create, read, update, default, delete
pub mod dashboard_ai_chatbot; // AI provider/model management and chatbot query/stream endpoints
pub mod dashboard_attachments; // Attachment list, download, ZIP and not-found, end to end
pub mod dashboard_auth; // Every /api/dashboard route requires the API key
pub mod dashboard_config_stats; // Config, stats, and error-handling endpoints
pub mod dashboard_send_email; // POST /emails/send queues exactly the message asked for
pub mod dashboard_session; // Browser login: HttpOnly session cookie, same-origin only
pub mod dashboard_sse_events; // Connected clients, SSE stream, event types, and subscriptions
pub mod dashboard_static_site; // Backend serves the built dashboard at /
pub mod dashboard_sync_cache_mcp; // Cached emails, sync status/trigger, and MCP tool endpoints
pub mod email_drafter_backends; // EmailDrafter Ollama, OpenAI, and OpenAI-compatible HTTP backends
pub mod fake_imap_append; // APPEND for the fake IMAP server
pub mod fake_imap_flags; // \Seen and CONDSTORE for the fake IMAP server
pub mod fake_imap_server; // TLS fake IMAP server shared by account-routing tests
pub mod fake_smtp_server; // TLS fake SMTP server shared by outbox/sending tests
pub mod flag_changes; // FLAGS-only refresh with CONDSTORE
pub mod flag_resync; // Flag resync refreshes cached flags from the server
pub mod folder_sync_and_jobs; // SyncService folder sync & JobPersistenceService lifecycle
pub mod health_probe; // GET /health is the open liveness probe
pub mod jobs_and_events; // Dashboard jobs HTTP handlers and EventBus integration wrappers
pub mod mcp_http; // MCP HTTP endpoint integration tests
pub mod mcp_read_tools; // MCP analysis, filter, and lookup tool handlers
pub mod mcp_stdio; // MCP stdio proxy integration tests
pub mod mcp_stdio_roundtrip; // The Claude Desktop path: stdio binaries to /mcp
pub mod message_id_lookup; // finding a message by Message-ID without SEARCH HEADER
pub mod microsoft_sign_in; // A new Outlook.com account: saved without a password, then signed in
pub mod multi_account_sync;
pub mod outbox_cleanup_logins; // Outbox cleanup: no pointless logins, backoff after a failure
pub mod outbox_requeue; // An email interrupted mid-send is sent after a restart
pub mod outbox_worker; // OutboxWorker: Outbox -> SMTP -> Sent, retries, orphan cleanup
pub mod outbox_worker_running; // The running outbox loop, claiming and the Sent cache
pub mod security_tests; // CORS, origin, auth, path traversal, rate limiting
pub mod session_sync; // SyncService::sync_all_folders (shared session) and full_sync_folder
pub mod smtp_send_lock; // send_email must not deadlock on the account-service lock
pub mod sync_binary_attachments; // rustymail-sync keeps attachment details
pub mod targeted_expunge; // Moves and deletes never purge other \Deleted messages
pub mod tool_dispatch; // High-level tools reach the dispatcher that has them
pub mod triage; // Triage propose against the fake IMAP server
pub mod triage_apply; // Triage apply: verified moves against the fake IMAP server
pub mod triage_auth_servers; // Only the account's own server's Authentication-Results count
pub mod triage_junk; // The spam-folder review against the fake IMAP server
pub mod triage_junk_apply; // Applying it: rescues, junk marks, no loop back
pub mod triage_runner; // TriageRunner::run_account, review_junk, dry_run, and backfill
pub mod write_tools_account_routing; // Write tools hit the named account's IMAP server; moves are verified
                                     // pub mod test_uid_search_fix; // TODO: Fix ImapSession import
pub mod dashboard_save_draft;
pub mod draft_tools_threading;
pub mod morpheus_tee; // Morpheus TEE exception to local-only AI
pub mod outbox_sends_stored_message;
pub mod synopsis_visible_text;
pub mod token_refresh_backoff; // Token refresh: backoff after a refused refresh // Outbox delivers the stored message (Message-ID, reply headers, Bcc via envelope) // POST /emails/draft: reply drafts saved to Drafts in their thread, never sent // draft_reply threads under the original; draft_email has no reply headers
