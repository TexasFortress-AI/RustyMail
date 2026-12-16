// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

mod autoconfig_fetch;

#[cfg(test)]
mod tests;

use super::mail_provider::{preferred_mail_host, provider_domains};
use hickory_resolver::proto::rr::{rdata::SRV, RData};
use hickory_resolver::TokioResolver;
use log::{debug, info};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Mozilla's ISPDB, the provider database Thunderbird uses; append a domain.
const ISPDB_URL: &str = "https://autoconfig.thunderbird.net/v1.1/";

#[derive(Error, Debug)]
pub enum AutodiscoveryError {
    #[error("DNS lookup failed: {0}")]
    DnsError(String),
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("XML parsing failed: {0}")]
    XmlError(String),
    #[error("No configuration found for domain: {0}")]
    NoConfigFound(String),
    #[error("Invalid email address: {0}")]
    InvalidEmail(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailConfig {
    pub imap_host: String,
    pub imap_port: u16,
    pub imap_use_tls: bool,
    pub imap_use_starttls: bool,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_use_tls: Option<bool>,
    pub smtp_use_starttls: Option<bool>,
    pub username_pattern: String, // e.g., "%EMAILADDRESS%" or "%EMAILLOCALPART%"
}

pub struct AutodiscoveryService {
    resolver: TokioResolver,
    http_client: Client,
}

fn google_mx(host: &str) -> bool {
    matches!(
        host.trim_end_matches('.').to_ascii_lowercase().as_str(),
        "smtp.google.com"
            | "aspmx.l.google.com"
            | "alt1.aspmx.l.google.com"
            | "alt2.aspmx.l.google.com"
            | "alt3.aspmx.l.google.com"
            | "alt4.aspmx.l.google.com"
            | "aspmx2.googlemail.com"
            | "aspmx3.googlemail.com"
            | "aspmx4.googlemail.com"
            | "aspmx5.googlemail.com"
    )
}

fn gmail_config() -> EmailConfig {
    EmailConfig {
        imap_host: "imap.gmail.com".into(),
        imap_port: 993,
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: Some("smtp.gmail.com".into()),
        smtp_port: Some(465),
        smtp_use_tls: Some(true),
        smtp_use_starttls: Some(false),
        username_pattern: "%EMAILADDRESS%".into(),
    }
}

impl AutodiscoveryService {
    pub fn new() -> Result<Self, AutodiscoveryError> {
        // Use default system resolver configuration with Tokio runtime
        let resolver = TokioResolver::builder_tokio()
            .map_err(|e| AutodiscoveryError::DnsError(e.to_string()))?
            .build()
            .map_err(|e| AutodiscoveryError::DnsError(e.to_string()))?;

        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(AutodiscoveryError::HttpError)?;

        Ok(Self {
            resolver,
            http_client,
        })
    }

    /// Discover email configuration for a given email address
    pub async fn discover(&self, email: &str) -> Result<EmailConfig, AutodiscoveryError> {
        info!("Starting mail provider discovery");

        let domain = self.extract_domain(email)?;
        debug!("Extracted domain: {}", domain);

        if matches!(
            domain.to_ascii_lowercase().as_str(),
            "gmail.com" | "googlemail.com"
        ) {
            return Ok(gmail_config());
        }
        // A Workspace domain may have no configuration document. Resolve once
        // and reuse its preferred MX for the provider fallback below.
        let mx = self
            .resolver
            .mx_lookup(domain.as_str())
            .await
            .ok()
            .and_then(|lookup| preferred_mail_host(&lookup));
        if mx.as_deref().is_some_and(google_mx) {
            return Ok(gmail_config());
        }

        // Try RFC 6186 DNS SRV records first
        if let Ok(config) = self.try_rfc6186(&domain).await {
            info!("Found configuration via RFC 6186 for {}", domain);
            return Ok(config);
        }

        // Try Mozilla Autoconfig
        if let Ok(config) = self.try_mozilla_autoconfig(email, &domain).await {
            info!("Found configuration via Mozilla Autoconfig for {}", domain);
            return Ok(config);
        }

        // Try the provider that hosts the domain's mail (MX record)
        if let Ok(config) = self.try_mail_provider(&domain, mx).await {
            info!("Found configuration via the mail provider of {}", domain);
            return Ok(config);
        }

        Err(AutodiscoveryError::NoConfigFound(domain))
    }

    fn extract_domain(&self, email: &str) -> Result<String, AutodiscoveryError> {
        email
            .split('@')
            .nth(1)
            .map(|s| s.to_string())
            .ok_or_else(|| AutodiscoveryError::InvalidEmail(email.to_string()))
    }

    fn first_srv(lookup: &hickory_resolver::lookup::Lookup) -> Option<&SRV> {
        lookup
            .answers()
            .iter()
            .find_map(|record| match &record.data {
                RData::SRV(srv) => Some(srv),
                _ => None,
            })
    }

    /// Try RFC 6186 DNS SRV record lookup
    async fn try_rfc6186(&self, domain: &str) -> Result<EmailConfig, AutodiscoveryError> {
        debug!("Attempting RFC 6186 autodiscovery for domain: {}", domain);

        // Try to find IMAPS SRV record first (more secure)
        let imap_record = format!("_imaps._tcp.{}", domain);
        let smtp_record = format!("_submission._tcp.{}", domain);

        let imap_result = self.resolver.srv_lookup(&imap_record).await;

        match imap_result {
            Ok(srv_records) => {
                if let Some(srv) = Self::first_srv(&srv_records) {
                    debug!(
                        "Found IMAPS SRV record: target={}, port={}",
                        srv.target, srv.port
                    );

                    let mut config = EmailConfig {
                        imap_host: srv.target.to_string().trim_end_matches('.').to_string(),
                        imap_port: srv.port,
                        imap_use_tls: true, // IMAPS uses implicit TLS
                        imap_use_starttls: false,
                        smtp_host: None,
                        smtp_port: None,
                        smtp_use_tls: None,
                        smtp_use_starttls: None,
                        username_pattern: "%EMAILADDRESS%".to_string(),
                    };

                    // Try to find SMTP submission service
                    if let Ok(smtp_records) = self.resolver.srv_lookup(&smtp_record).await {
                        if let Some(smtp_srv) = Self::first_srv(&smtp_records) {
                            debug!(
                                "Found SMTP submission SRV record: target={}, port={}",
                                smtp_srv.target, smtp_srv.port
                            );
                            config.smtp_host = Some(
                                smtp_srv
                                    .target
                                    .to_string()
                                    .trim_end_matches('.')
                                    .to_string(),
                            );
                            config.smtp_port = Some(smtp_srv.port);
                            config.smtp_use_tls = Some(smtp_srv.port == 465); // Port 465 uses implicit TLS
                            config.smtp_use_starttls = Some(smtp_srv.port == 587);
                            // Port 587 uses STARTTLS
                        }
                    }

                    return Ok(config);
                }
            }
            Err(e) => {
                debug!("IMAPS SRV lookup failed, trying IMAP with STARTTLS: {}", e);

                // Fallback: try IMAP with STARTTLS
                let imap_starttls_record = format!("_imap._tcp.{}", domain);
                if let Ok(srv_records) = self.resolver.srv_lookup(&imap_starttls_record).await {
                    if let Some(srv) = Self::first_srv(&srv_records) {
                        debug!(
                            "Found IMAP SRV record: target={}, port={}",
                            srv.target, srv.port
                        );

                        let mut config = EmailConfig {
                            imap_host: srv.target.to_string().trim_end_matches('.').to_string(),
                            imap_port: srv.port,
                            imap_use_tls: srv.port == 993, // Port 993 = IMAPS
                            imap_use_starttls: srv.port != 993,
                            smtp_host: None,
                            smtp_port: None,
                            smtp_use_tls: None,
                            smtp_use_starttls: None,
                            username_pattern: "%EMAILADDRESS%".to_string(),
                        };

                        // Try to find SMTP submission service
                        if let Ok(smtp_records) = self.resolver.srv_lookup(&smtp_record).await {
                            if let Some(smtp_srv) = Self::first_srv(&smtp_records) {
                                config.smtp_host = Some(
                                    smtp_srv
                                        .target
                                        .to_string()
                                        .trim_end_matches('.')
                                        .to_string(),
                                );
                                config.smtp_port = Some(smtp_srv.port);
                                config.smtp_use_tls = Some(smtp_srv.port == 465);
                                config.smtp_use_starttls = Some(smtp_srv.port == 587);
                            }
                        }

                        return Ok(config);
                    }
                }
            }
        }

        Err(AutodiscoveryError::DnsError(format!(
            "No SRV records found for {}",
            domain
        )))
    }

    /// Look up the ISPDB entry of the provider hosting `domain`'s mail. Only
    /// the provider's domain is sent, never the email address.
    async fn try_mail_provider(
        &self,
        domain: &str,
        mx: Option<String>,
    ) -> Result<EmailConfig, AutodiscoveryError> {
        let host = mx.ok_or_else(|| AutodiscoveryError::NoConfigFound(domain.to_string()))?;
        debug!("Mail for {} is hosted by {}", domain, host);
        let urls = provider_domains(&host, domain)
            .into_iter()
            .map(|provider| format!("{}{}", ISPDB_URL, provider))
            .collect();
        self.fetch_autoconfig(urls, domain).await
    }

    /// Parse Mozilla Autoconfig XML
    fn parse_mozilla_autoconfig(&self, xml: &str) -> Result<EmailConfig, AutodiscoveryError> {
        use quick_xml::de::from_str;
        use serde::Deserialize;

        #[derive(Debug, Deserialize)]
        struct ClientConfig {
            #[serde(rename = "emailProvider")]
            email_provider: EmailProvider,
        }

        #[derive(Debug, Deserialize)]
        struct EmailProvider {
            #[serde(rename = "incomingServer", default)]
            incoming_servers: Vec<IncomingServer>,
            #[serde(rename = "outgoingServer", default)]
            outgoing_servers: Vec<OutgoingServer>,
        }

        #[derive(Debug, Deserialize)]
        struct IncomingServer {
            #[serde(rename = "@type")]
            server_type: String,
            hostname: String,
            port: u16,
            #[serde(rename = "socketType")]
            socket_type: String,
            username: String,
        }

        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct OutgoingServer {
            #[serde(rename = "@type")]
            server_type: String,
            hostname: String,
            port: u16,
            #[serde(rename = "socketType")]
            socket_type: String,
            username: String,
        }

        let config: ClientConfig =
            from_str(xml).map_err(|e| AutodiscoveryError::XmlError(e.to_string()))?;

        // Find IMAP server (prefer IMAP over POP3)
        let imap_server = config
            .email_provider
            .incoming_servers
            .iter()
            .find(|s| s.server_type.to_lowercase() == "imap")
            .ok_or_else(|| AutodiscoveryError::XmlError("No IMAP server found".to_string()))?;

        // Parse socket type for TLS settings
        let imap_socket_type = imap_server.socket_type.to_uppercase();
        let imap_use_tls = imap_socket_type == "SSL";
        let imap_use_starttls = imap_socket_type == "STARTTLS";

        let mut email_config = EmailConfig {
            imap_host: imap_server.hostname.clone(),
            imap_port: imap_server.port,
            imap_use_tls,
            imap_use_starttls,
            smtp_host: None,
            smtp_port: None,
            smtp_use_tls: None,
            smtp_use_starttls: None,
            username_pattern: imap_server.username.clone(),
        };

        // Add SMTP config if available
        if let Some(smtp_server) = config.email_provider.outgoing_servers.first() {
            let smtp_use_tls = smtp_server.socket_type.to_uppercase() == "SSL";
            let smtp_use_starttls = smtp_server.socket_type.to_uppercase() == "STARTTLS";

            email_config.smtp_host = Some(smtp_server.hostname.clone());
            email_config.smtp_port = Some(smtp_server.port);
            email_config.smtp_use_tls = Some(smtp_use_tls);
            email_config.smtp_use_starttls = Some(smtp_use_starttls);
        }

        Ok(email_config)
    }
}
