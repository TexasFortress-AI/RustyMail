// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The descriptions of the low-level MCP tools, one file per area. Each list keeps
//! the order clients have always seen.

mod analysis;
mod cached_mail;
mod evidence;
mod folders;
mod messages;
mod sending;

/// Every tool, in MCP (JSON-RPC) format.
pub fn jsonrpc_tools() -> Vec<serde_json::Value> {
    [
        folders::jsonrpc(),
        messages::jsonrpc(),
        cached_mail::jsonrpc(),
        sending::jsonrpc(),
        analysis::jsonrpc(),
        evidence::jsonrpc(),
    ]
    .concat()
}

/// Every tool, in the dashboard's format.
pub fn dashboard_tools() -> Vec<serde_json::Value> {
    [
        folders::dashboard(),
        messages::dashboard(),
        cached_mail::dashboard(),
        sending::dashboard(),
        messages::dashboard_read_state(),
        analysis::dashboard(),
        evidence::dashboard(),
    ]
    .concat()
}
