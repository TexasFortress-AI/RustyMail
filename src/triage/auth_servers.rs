// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which receiving servers' Authentication-Results each account believes
//! (TRIAGE_AUTHSERV_IDS). Each mail server signs its header with its own name
//! (its authserv-id); RFC 8601 section 7.1 asks readers to believe only the
//! names of their own servers. An account with none listed believes nothing.

use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct TrustedAuthServers {
    by_account: HashMap<String, Vec<String>>,
}

impl TrustedAuthServers {
    /// Parse comma-separated `account=server` pairs, e.g.
    /// `you@example.com=mx.google.com,work@example.org=mail.example.org`. An
    /// account may appear more than once to trust several servers.
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut by_account: HashMap<String, Vec<String>> = HashMap::new();
        for entry in list.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            // Server names never hold '=', so the last one splits the pair.
            let (account, server) = entry
                .rsplit_once('=')
                .map(|(a, s)| (a.trim().to_ascii_lowercase(), s.trim().to_ascii_lowercase()))
                .filter(|(a, s)| a.contains('@') && !s.is_empty())
                .ok_or_else(|| {
                    format!("TRIAGE_AUTHSERV_IDS entries are account=server, not: {entry}")
                })?;
            by_account.entry(account).or_default().push(server);
        }
        Ok(Self { by_account })
    }

    /// The servers whose results this account believes; empty if none listed.
    pub fn for_account(&self, account: &str) -> &[String] {
        self.by_account
            .get(&account.trim().to_ascii_lowercase())
            .map_or(&[], Vec::as_slice)
    }
}
