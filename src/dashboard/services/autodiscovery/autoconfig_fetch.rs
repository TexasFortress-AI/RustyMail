// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Fetches Mozilla autoconfig documents over HTTP.

use super::{AutodiscoveryError, AutodiscoveryService, EmailConfig, ISPDB_URL};
use log::{debug, warn};

impl AutodiscoveryService {
    /// Try Mozilla Autoconfig protocol
    pub(super) async fn try_mozilla_autoconfig(
        &self,
        email: &str,
        domain: &str,
    ) -> Result<EmailConfig, AutodiscoveryError> {
        debug!("Attempting Mozilla Autoconfig for domain: {}", domain);

        // Try autoconfig URLs in order of preference as per Mozilla spec
        let urls = vec![
            // 1. Domain-hosted autoconfig (HTTPS)
            format!(
                "https://autoconfig.{}/mail/config-v1.1.xml?emailaddress={}",
                domain, email
            ),
            // 2. Well-known location (HTTPS)
            format!(
                "https://{}/.well-known/autoconfig/mail/config-v1.1.xml?emailaddress={}",
                domain, email
            ),
            // 3. Mozilla ISPDB (centralized database that Thunderbird uses)
            format!("{}{}", ISPDB_URL, domain),
            // 4. Fallback to HTTP if HTTPS fails (less secure but some providers only support HTTP)
            format!(
                "http://autoconfig.{}/mail/config-v1.1.xml?emailaddress={}",
                domain, email
            ),
        ];

        self.fetch_autoconfig(urls, domain).await
    }

    /// The first autoconfig document among `urls` that parses.
    pub async fn fetch_autoconfig(
        &self,
        urls: Vec<String>,
        domain: &str,
    ) -> Result<EmailConfig, AutodiscoveryError> {
        for url in urls {
            debug!("Trying Mozilla Autoconfig URL: {}", url);

            match self.http_client.get(&url).send().await {
                Ok(response) if response.status().is_success() => {
                    let xml_text = response.text().await?;
                    debug!("Received autoconfig XML response");

                    match self.parse_mozilla_autoconfig(&xml_text) {
                        Ok(config) => return Ok(config),
                        Err(e) => {
                            warn!("Failed to parse autoconfig XML from {}: {}", url, e);
                            continue;
                        }
                    }
                }
                Ok(response) => {
                    debug!(
                        "Autoconfig URL {} returned status: {}",
                        url,
                        response.status()
                    );
                }
                Err(e) => {
                    debug!("Failed to fetch autoconfig from {}: {}", url, e);
                }
            }
        }

        Err(AutodiscoveryError::NoConfigFound(domain.to_string()))
    }
}
