// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Browser OAuth for Gmail and Workspace. Only a still-open, authenticated
//! dashboard completes sign-in. The public browser callback never writes mail data.
use super::{
    compute_code_challenge, generate_code_verifier, generate_random_string, OAuthTokenResponse,
};
use crate::dashboard::services::{Account, OAuthProviderConfig};
use serde::Deserialize;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::{watch, Mutex};

const MAIL: &str = "https://mail.google.com/";
const TIMEOUT: Duration = Duration::from_secs(600);
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";

#[derive(Deserialize)]
pub struct Request {
    pub email: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_default: bool,
}

struct Pending {
    created: Instant,
    request: Request,
    verifier: String,
    changed: watch::Sender<()>,
    answer: Option<Result<String, &'static str>>,
}

pub struct Google {
    config: Option<OAuthProviderConfig>,
    pending: Mutex<HashMap<String, Pending>>,
    http: reqwest::Client,
    token_url: String,
    userinfo: String,
}

#[derive(Deserialize)]
struct Identity {
    email: String,
    email_verified: bool,
}

impl Google {
    pub fn from_env() -> Self {
        let config = (|| {
            let client_id = std::env::var("GOOGLE_CLIENT_ID").ok()?;
            let port = std::env::var("REST_PORT").ok()?.parse::<u16>().ok()?;
            if !client_id.ends_with(".apps.googleusercontent.com") || port == 0 {
                return None;
            }
            Some(OAuthProviderConfig {
                client_id,
                client_secret: std::env::var("GOOGLE_CLIENT_SECRET")
                    .ok()
                    .filter(|s| !s.is_empty()),
                redirect_base_url: format!("http://127.0.0.1:{port}"),
            })
        })();
        Self {
            config,
            pending: Mutex::new(HashMap::new()),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(25))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("Google HTTP client"),
            token_url: TOKEN_URL.into(),
            userinfo: USERINFO.into(),
        }
    }

    pub fn configured(&self) -> bool {
        self.config.is_some()
    }

    fn client(&self) -> Result<&OAuthProviderConfig, &'static str> {
        self.config
            .as_ref()
            .ok_or("Open Local Mail → Settings → Google and import a Desktop app registration.")
    }

    fn redirect(client: &OAuthProviderConfig) -> String {
        use crate::dashboard::api::routes::{DASHBOARD_SCOPE, GOOGLE_CALLBACK_PATH};
        format!(
            "{}{}{}",
            client.redirect_base_url, DASHBOARD_SCOPE, GOOGLE_CALLBACK_PATH
        )
    }

    pub async fn begin(&self, mut request: Request) -> Result<(String, String), &'static str> {
        let client = self.client()?;
        request.email = request.email.trim().to_ascii_lowercase();
        if request.email.len() > 254
            || request.email.matches('@').count() != 1
            || request.email.chars().any(char::is_whitespace)
            || !request
                .email
                .split_once('@')
                .is_some_and(|(a, d)| !a.is_empty() && d.contains('.'))
        {
            return Err("Enter your primary Google email address.");
        }
        let key = generate_random_string(32);
        let verifier = generate_code_verifier();
        let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
        url.query_pairs_mut()
            .append_pair("client_id", &client.client_id)
            .append_pair("redirect_uri", &Self::redirect(client))
            .append_pair("response_type", "code")
            .append_pair("scope", &format!("openid email {MAIL}"))
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent")
            .append_pair("login_hint", &request.email)
            .append_pair("state", &key)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &compute_code_challenge(&verifier));
        let mut pending = self.pending.lock().await;
        pending.retain(|_, p| p.created.elapsed() < TIMEOUT && p.request.email != request.email);
        if pending.len() >= 16 {
            return Err("Too many sign-ins in progress. Try again in a few minutes.");
        }
        pending.insert(
            key.clone(),
            Pending {
                created: Instant::now(),
                request,
                verifier,
                changed: watch::channel(()).0,
                answer: None,
            },
        );
        Ok((url.into(), key))
    }

    pub async fn receive(&self, key: &str, code: Option<String>) -> bool {
        let mut pending = self.pending.lock().await;
        let Some(p) = pending.get_mut(key) else {
            return false;
        };
        if p.created.elapsed() >= TIMEOUT || p.answer.is_some() {
            return false;
        }
        p.answer=Some(code.filter(|s| !s.is_empty()).ok_or("Google sign-in was cancelled or denied. Check Workspace access with your administrator if needed."));
        p.changed.send_replace(());
        true
    }

    pub async fn cancel(&self, key: &str) {
        self.pending.lock().await.remove(key);
    }

    /// Subscribe under the same lock as receive. Never hold the lock while
    /// waiting for the browser. Removing the entry also wakes a cancelled wait.
    pub async fn wait_for_browser(&self, key: &str, max_wait: Duration) {
        let (mut changed, wait) = {
            let pending = self.pending.lock().await;
            let Some(p) = pending.get(key) else { return };
            if p.answer.is_some() {
                return;
            }
            (
                p.changed.subscribe(),
                max_wait.min(TIMEOUT.saturating_sub(p.created.elapsed())),
            )
        };
        let _ = tokio::time::timeout(wait, changed.changed()).await;
    }

    pub async fn finish(&self, key: &str) -> Result<Option<Account>, &'static str> {
        let p = {
            let mut pending = self.pending.lock().await;
            pending.retain(|_, p| p.created.elapsed() < TIMEOUT);
            let current = pending
                .get(key)
                .ok_or("This sign-in expired. Start again.")?;
            if current.answer.is_none() {
                return Ok(None);
            }
            pending.remove(key).unwrap()
        };
        let code = p.answer.unwrap()?;
        let client = self.client()?;
        let redirect = Self::redirect(client);
        let mut fields = client.client_fields();
        fields.extend([
            ("code", code.as_str()),
            ("code_verifier", &p.verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &redirect),
        ]);
        let tokens = self.tokens(&fields).await?;
        let scopes = tokens.scope.as_deref().unwrap_or_default().trim();
        if scopes.is_empty() {
            return Err("Local Mail couldn’t confirm Gmail access. Try signing in again.");
        }
        if !scopes.split_whitespace().any(|scope| scope == MAIL) {
            return Err(
                "Gmail access wasn’t included. Review the Gmail permission when you sign in again.",
            );
        }
        if tokens
            .refresh_token
            .as_deref()
            .unwrap_or_default()
            .is_empty()
        {
            return Err("Google did not grant offline access. Please sign in again.");
        }
        let identity: Identity = self
            .http
            .get(&self.userinfo)
            .bearer_auth(&tokens.access_token)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|_| "Could not check the Google account.")?
            .json()
            .await
            .map_err(|_| "Could not verify the Google email address.")?;
        if !identity.email_verified || !identity.email.eq_ignore_ascii_case(&p.request.email) {
            return Err(
                "The Google account doesn’t match. Enter its primary email address and try again.",
            );
        }
        Ok(Some(google_account(p.request, tokens)))
    }

    pub async fn refresh(&self, refresh: &str) -> Result<OAuthTokenResponse, &'static str> {
        let mut fields = self.client()?.client_fields();
        fields.extend([("grant_type", "refresh_token"), ("refresh_token", refresh)]);
        self.tokens(&fields).await
    }

    async fn tokens(&self, fields: &[(&str, &str)]) -> Result<OAuthTokenResponse, &'static str> {
        let response = self
            .http
            .post(&self.token_url)
            .form(fields)
            .send()
            .await
            .map_err(|_| "Google could not be reached. Try again later.")?;
        if !response.status().is_success() {
            let result = response
                .json::<serde_json::Value>()
                .await
                .unwrap_or_default();
            return Err(match result["error"].as_str(){
                Some("invalid_grant")=>"Google access expired or was revoked. Sign in again.",
                Some("invalid_client")=>"Check the Desktop app registration in Local Mail → Settings → Google.",
                _=>"Google could not authorize Local Mail. Check your Google Cloud app and Workspace policy."
            });
        }
        let tokens: OAuthTokenResponse = response
            .json()
            .await
            .map_err(|_| "Incomplete response from Google.")?;
        if tokens.access_token.is_empty()
            || tokens.expires_in == 0
            || tokens.expires_in > 86400
            || !tokens.token_type.eq_ignore_ascii_case("bearer")
        {
            return Err("Invalid authorization response from Google.");
        }
        Ok(tokens)
    }
}

fn google_account(request: Request, tokens: OAuthTokenResponse) -> Account {
    let email = request.email;
    Account {
        id: email.clone(),
        email_address: email.clone(),
        display_name: if request.name.trim().is_empty() {
            email.clone()
        } else {
            request.name
        },
        provider_type: Some("Google".into()),
        imap_host: "imap.gmail.com".into(),
        imap_port: 993,
        imap_user: email.clone(),
        imap_pass: String::new(),
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: Some("smtp.gmail.com".into()),
        smtp_port: Some(465),
        smtp_user: Some(email),
        smtp_pass: None,
        smtp_use_tls: Some(true),
        smtp_use_starttls: Some(false),
        oauth_provider: Some("google".into()),
        oauth_access_token: Some(tokens.access_token),
        oauth_refresh_token: tokens.refresh_token,
        oauth_token_expiry: Some(chrono::Utc::now().timestamp() + tokens.expires_in as i64),
        is_active: true,
        is_default: request.is_default,
        connection_status: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn configured() -> Google {
        let mut google = Google::from_env();
        google.config = Some(OAuthProviderConfig {
            client_id: "desktop.apps.googleusercontent.com".into(),
            client_secret: Some("sample".into()),
            redirect_base_url: "http://127.0.0.1:9467".into(),
        });
        google
    }
    fn request() -> Request {
        Request {
            email: "Person@work.test".into(),
            name: "Work".into(),
            is_default: false,
        }
    }

    #[tokio::test]
    async fn browser_wait_wakes_on_callback_or_cancel_and_handles_early_answers() {
        let google = configured();
        for cancel in [false, true] {
            let (_, key) = google.begin(request()).await.unwrap();
            let wait = google.wait_for_browser(&key, Duration::from_secs(20));
            let notify = async {
                tokio::task::yield_now().await;
                if cancel {
                    google.cancel(&key).await;
                } else {
                    assert!(google.receive(&key, None).await);
                }
            };
            tokio::time::timeout(Duration::from_secs(1), async {
                tokio::join!(biased; wait, notify);
                google.wait_for_browser(&key, Duration::from_secs(20)).await;
            })
            .await
            .unwrap();
            assert!(google.finish(&key).await.is_err());
        }
        let (_, key) = google.begin(request()).await.unwrap();
        google
            .wait_for_browser(&key, Duration::from_millis(1))
            .await;
        assert!(google.finish(&key).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn browser_flow_is_bound_to_one_expiring_request() {
        let google = configured();
        let (url, key) = google.begin(request()).await.unwrap();
        let parsed = reqwest::Url::parse(&url).unwrap();
        assert_eq!(parsed.host_str(), Some("accounts.google.com"));
        let fields: HashMap<_, _> = parsed.query_pairs().collect();
        assert_eq!(fields["access_type"], "offline");
        assert_eq!(fields["code_challenge_method"], "S256");
        assert_eq!(
            fields["redirect_uri"],
            "http://127.0.0.1:9467/api/dashboard/oauth/callback/google"
        );
        assert!(!fields.contains_key("client_secret"));
        assert!(google.finish(&key).await.unwrap().is_none());
        assert!(!google.receive("invalid", None).await);
        assert!(google.receive(&key, None).await);
        assert!(!google.receive(&key, Some("unused".into())).await);
        assert!(google
            .finish(&key)
            .await
            .unwrap_err()
            .contains("cancelled or denied"));
        assert!(google.finish(&key).await.is_err());
        let (_, key) = google.begin(request()).await.unwrap();
        google.pending.lock().await.get_mut(&key).unwrap().created -= TIMEOUT;
        assert!(!google.receive(&key, None).await);
        assert!(google.finish(&key).await.is_err());
    }

    #[tokio::test]
    async fn mock_exchange_checks_grants_and_identity_then_refreshes_without_reconsent() {
        let mut google = configured();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        google.token_url = format!("http://{}/token", listener.local_addr().unwrap());
        google.userinfo = format!("http://{}/identity", listener.local_addr().unwrap());
        let mock = tokio::spawn(async move {
            let token = r#"{"access_token":"access","token_type":"Bearer","expires_in":3600,"refresh_token":"offline","scope":"https://mail.google.com/"}"#;
            for (expected, body) in [
                (
                    "code_verifier=",
                    r#"{"access_token":"access","token_type":"Bearer","expires_in":3600}"#,
                ),
                (
                    "code_verifier=",
                    r#"{"access_token":"access","token_type":"Bearer","expires_in":3600,"scope":"   "}"#,
                ),
                (
                    "code_verifier=",
                    r#"{"access_token":"access","token_type":"Bearer","expires_in":3600,"scope":"openid email"}"#,
                ),
                (
                    "code_verifier=",
                    r#"{"access_token":"access","token_type":"Bearer","expires_in":3600,"scope":"openid email https://mail.google.com/"}"#,
                ),
                ("code_verifier=", token),
                (
                    "GET /identity",
                    r#"{"email":"other@work.test","email_verified":true}"#,
                ),
                ("code_verifier=", token),
                (
                    "GET /identity",
                    r#"{"email":"person@work.test","email_verified":true}"#,
                ),
                (
                    "grant_type=refresh_token",
                    r#"{"access_token":"next","token_type":"Bearer","expires_in":3600}"#,
                ),
            ] {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 4096];
                let mut read = 0;
                while !String::from_utf8_lossy(&buf[..read]).contains(expected) {
                    let n = stream.read(&mut buf[read..]).await.unwrap();
                    assert!(n > 0);
                    read += n;
                }
                let reply=format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",body.len(),body);
                stream.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        for expected in [
            "couldn’t confirm Gmail access",
            "couldn’t confirm Gmail access",
            "Gmail access wasn’t included",
            "did not grant offline access",
        ] {
            let (_, key) = google.begin(request()).await.unwrap();
            assert!(google.receive(&key, Some("sample".into())).await);
            assert!(google.finish(&key).await.unwrap_err().contains(expected));
        }
        for valid in [false, true] {
            let (_, key) = google.begin(request()).await.unwrap();
            assert!(google.receive(&key, Some("sample".into())).await);
            let result = google.finish(&key).await;
            if !valid {
                assert!(result.is_err());
                continue;
            }
            let account = result.unwrap().unwrap();
            assert_eq!(account.imap_host, "imap.gmail.com");
            assert_eq!(account.oauth_provider.as_deref(), Some("google"));
            assert!(account.imap_pass.is_empty());
            let next = google
                .refresh(account.oauth_refresh_token.as_deref().unwrap())
                .await
                .unwrap();
            assert_eq!(next.access_token, "next");
            assert!(next.refresh_token.is_none());
        }
        mock.await.unwrap();
    }
}

#[cfg(test)]
#[tokio::test]
#[serial_test::serial]
async fn google_account_survives_restart_and_renewal_without_new_refresh_token() {
    use crate::dashboard::services::AccountService;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("accounts.json");
    let path = file.to_str().unwrap();
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    let previous = std::env::var_os("ENCRYPTION_MASTER_KEY");
    std::env::set_var("ENCRYPTION_MASTER_KEY", "ba".repeat(32));
    let mut first = AccountService::new(path);
    let mut second = AccountService::new(path);
    let mut third = AccountService::new(path);
    if let Some(value) = previous {
        std::env::set_var("ENCRYPTION_MASTER_KEY", value);
    } else {
        std::env::remove_var("ENCRYPTION_MASTER_KEY");
    }
    first.initialize(db.clone()).await.unwrap();
    let email = "demo@workspace.test";
    let account = google_account(
        Request {
            email: email.into(),
            name: "Test".into(),
            is_default: false,
        },
        OAuthTokenResponse {
            id_token: None,
            access_token: "initial-grant".into(),
            refresh_token: Some("keep-renewal".into()),
            token_type: "Bearer".into(),
            scope: Some(MAIL.into()),
            expires_in: 3600,
        },
    );
    first.create_account(account).await.unwrap();
    drop(first);
    second.initialize(db.clone()).await.unwrap();
    second
        .update_oauth_tokens(email, "next-grant", None, 2345678901)
        .await
        .unwrap();
    drop(second);
    third.initialize(db.clone()).await.unwrap();
    let saved = third.get_account(email).await.unwrap();
    assert_eq!(saved.oauth_refresh_token.as_deref(), Some("keep-renewal"));
    assert_eq!(saved.oauth_access_token.as_deref(), Some("next-grant"));
    let raw = std::fs::read_to_string(file).unwrap();
    assert!(!raw.contains("keep-renewal") && !raw.contains("next-grant"));
    let stored: String = sqlx::query_scalar("SELECT oauth_refresh_token FROM accounts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(stored.starts_with("ENC:v1:"));
}
