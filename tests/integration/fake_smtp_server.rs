// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Minimal TLS fake SMTP server for in-process integration tests.

use super::fake_imap_server::self_signed_tls_acceptor;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[derive(Default)]
pub struct FakeSmtpState {
    pub mail_from: Vec<String>,
    pub rcpt_to: Vec<String>,
    pub messages: Vec<String>,
    pub reject_rcpt: bool,
    /// Take the message, then hang up without answering, as when a connection
    /// drops after the server has received it.
    pub drop_after_data: bool,
}

pub type SharedSmtp = Arc<Mutex<FakeSmtpState>>;

pub async fn spawn_fake_smtp(reject_rcpt: bool) -> (u16, SharedSmtp) {
    let state = Arc::new(Mutex::new(FakeSmtpState {
        reject_rcpt,
        ..Default::default()
    }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = self_signed_tls_acceptor();
    let shared = state.clone();

    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let state = shared.clone();
            tokio::spawn(async move {
                if let Ok(tls) = acceptor.accept(stream).await {
                    serve_smtp(tls, state).await;
                }
            });
        }
    });

    (port, state)
}

async fn serve_smtp(
    stream: tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    state: SharedSmtp,
) {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut lines = BufReader::new(read_half).lines();
    let _ = write_half
        .write_all(b"220 127.0.0.1 ESMTP FakeSMTP\r\n")
        .await;
    let _ = write_half.flush().await;

    let mut in_data = false;
    let mut current_data = String::new();

    while let Ok(Some(line)) = lines.next_line().await {
        if in_data {
            if line == "." {
                let drop_now = {
                    let mut st = state.lock().unwrap();
                    st.messages.push(current_data.clone());
                    st.drop_after_data
                };
                if drop_now {
                    return;
                }
                current_data.clear();
                in_data = false;
                let _ = write_half.write_all(b"250 2.0.0 Ok\r\n").await;
                let _ = write_half.flush().await;
            } else {
                current_data.push_str(&line);
                current_data.push_str("\r\n");
            }
            continue;
        }

        let upper = line.to_ascii_uppercase();
        let reply: &[u8] = if upper.starts_with("EHLO") || upper.starts_with("HELO") {
            b"250-127.0.0.1\r\n250-AUTH PLAIN LOGIN\r\n250 8BITMIME\r\n"
        } else if upper.starts_with("AUTH ") {
            b"235 2.7.0 Authentication successful\r\n"
        } else if upper.starts_with("MAIL FROM:") {
            state.lock().unwrap().mail_from.push(line.clone());
            b"250 2.1.0 Ok\r\n"
        } else if upper.starts_with("RCPT TO:") {
            let mut st = state.lock().unwrap();
            st.rcpt_to.push(line.clone());
            if st.reject_rcpt {
                b"550 5.1.1 Mailbox unavailable\r\n"
            } else {
                b"250 2.1.5 Ok\r\n"
            }
        } else if upper == "DATA" {
            in_data = true;
            b"354 End data with <CR><LF>.<CR><LF>\r\n"
        } else if upper == "RSET" || upper == "NOOP" {
            b"250 2.0.0 Ok\r\n"
        } else if upper == "QUIT" {
            let _ = write_half.write_all(b"221 2.0.0 Bye\r\n").await;
            let _ = write_half.flush().await;
            break;
        } else {
            b"500 5.5.1 Unknown command\r\n"
        };

        if write_half.write_all(reply).await.is_err() || write_half.flush().await.is_err() {
            break;
        }
    }
}
