// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The runner believes Authentication-Results only from the account's own
//! receiving server (TRIAGE_AUTHSERV_IDS), end to end against fake IMAP.

use super::fake_imap_server::spawn_fake_imap;
use super::triage::{raw, runner, store, ACCOUNT};
use rustymail::imap::account_connect::ImapAccount;
use rustymail::triage::auth_servers::TrustedAuthServers;
use rustymail::triage::runner::RunOptions;
use serial_test::serial;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const SPF_FAIL: &str = "spf=fail smtp.mailfrom=x@shop.test; dkim=none";

fn fake_account(port: u16) -> ImapAccount {
    std::env::set_var("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    ImapAccount {
        email_address: ACCOUNT.to_string(),
        imap_host: "127.0.0.1".to_string(),
        imap_port: port as i64,
        imap_user: ACCOUNT.to_string(),
        imap_pass: "pw".to_string(),
        imap_use_tls: true,
        imap_use_starttls: false,
        oauth_provider: None,
        oauth_access_token: None,
    }
}

#[tokio::test]
#[serial]
async fn only_the_accounts_own_server_is_believed() {
    let (port, mailbox) =
        spawn_fake_imap(vec![(30, "<own@a.test>"), (31, "<forged@a.test>")]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        for (id, writer) in [
            ("<own@a.test>", "mx.example.test"),
            ("<forged@a.test>", "forged.example"),
        ] {
            let header = format!("Authentication-Results: {writer}; {SPF_FAIL}\r\n");
            mb.raw_bodies.insert(
                id.to_string(),
                raw("deals@shop.test", "Offer", &header, id, "Buy now."),
            );
        }
    }
    let mut triage = runner(store().await, Arc::new(AtomicBool::new(false)));
    triage.auth_servers = TrustedAuthServers::parse(&format!("{ACCOUNT}=mx.example.test")).unwrap();

    let summary = triage
        .run_account(&fake_account(port), RunOptions::default())
        .await
        .expect("run_account");

    let proposals = triage
        .store
        .proposals_to_apply(ACCOUNT, "INBOX")
        .await
        .unwrap();
    let by_uid: HashMap<u32, _> = proposals.into_iter().map(|p| (p.uid, p)).collect();
    assert_eq!(by_uid[&30].source, "rule", "our server's SPF fail files it");
    assert!(
        by_uid[&30].reason.contains("SPF fail"),
        "{}",
        by_uid[&30].reason
    );
    assert_eq!(
        by_uid[&31].source, "model",
        "another server's verdict is not ours"
    );
    assert!(summary.untrusted_auth_servers.contains("forged.example"));
}
