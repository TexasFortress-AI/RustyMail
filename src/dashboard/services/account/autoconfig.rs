// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Configuring an account from its email domain.

use super::*;

impl AccountService {
    /// Auto-configure email settings based on email address
    pub async fn auto_configure(
        &self,
        email_address: &str,
    ) -> Result<AutoConfigResult, AccountError> {
        debug!("Auto-configuring for email: {}", email_address);

        // Extract domain from email
        let domain = Self::extract_domain(email_address)?;
        debug!("Extracted domain: {}", domain);

        // Query provider templates from database
        let template = self.find_provider_template(&domain).await?;

        match template {
            Some(tmpl) => {
                info!(
                    "Found provider template for domain: {} ({})",
                    domain, tmpl.display_name
                );
                Ok(AutoConfigResult {
                    provider_found: true,
                    provider_type: Some(tmpl.provider_type),
                    display_name: Some(tmpl.display_name),
                    imap_host: Some(tmpl.imap_host),
                    imap_port: Some(tmpl.imap_port),
                    imap_use_tls: Some(tmpl.imap_use_tls),
                    imap_use_starttls: Some(tmpl.imap_use_starttls),
                    smtp_host: Some(tmpl.smtp_host),
                    smtp_port: Some(tmpl.smtp_port),
                    smtp_use_tls: Some(tmpl.smtp_use_tls),
                    smtp_use_starttls: Some(tmpl.smtp_use_starttls),
                    supports_oauth: tmpl.supports_oauth,
                    oauth_provider: tmpl.oauth_provider,
                })
            }
            None => {
                info!("No provider template found for domain: {}", domain);
                Ok(AutoConfigResult {
                    provider_found: false,
                    provider_type: None,
                    display_name: None,
                    imap_host: None,
                    imap_port: None,
                    imap_use_tls: None,
                    imap_use_starttls: None,
                    smtp_host: None,
                    smtp_port: None,
                    smtp_use_tls: None,
                    smtp_use_starttls: None,
                    supports_oauth: false,
                    oauth_provider: None,
                })
            }
        }
    }

    /// Extract domain from email address
    fn extract_domain(email: &str) -> Result<String, AccountError> {
        let parts: Vec<&str> = email.split('@').collect();
        if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
            return Err(AccountError::InvalidEmail(format!(
                "Invalid email format: {}",
                email
            )));
        }
        Ok(parts[1].to_lowercase())
    }

    /// Find provider template by domain
    async fn find_provider_template(
        &self,
        domain: &str,
    ) -> Result<Option<ProviderTemplate>, AccountError> {
        let db = self.db()?;

        // Query all provider templates
        let rows = sqlx::query(
            r#"
            SELECT
                provider_type,
                display_name,
                domain_patterns,
                imap_host,
                imap_port,
                imap_use_tls,
                imap_use_starttls,
                smtp_host,
                smtp_port,
                smtp_use_tls,
                smtp_use_starttls,
                supports_oauth,
                oauth_provider
            FROM provider_templates
            "#,
        )
        .fetch_all(db)
        .await?;

        // Check each template's domain patterns
        for row in rows {
            let domain_patterns_json: String = row.get("domain_patterns");
            let domain_patterns: Vec<String> = serde_json::from_str(&domain_patterns_json)?;

            // Check if domain matches any pattern
            if domain_patterns.iter().any(|pattern| domain == pattern) {
                return Ok(Some(ProviderTemplate {
                    provider_type: row.get::<Option<String>, _>("provider_type").unwrap(),
                    display_name: row.get("display_name"),
                    domain_patterns,
                    imap_host: row.get("imap_host"),
                    imap_port: row.get("imap_port"),
                    imap_use_tls: row.get("imap_use_tls"),
                    imap_use_starttls: row.get("imap_use_starttls"),
                    smtp_host: row.get("smtp_host"),
                    smtp_port: row.get("smtp_port"),
                    smtp_use_tls: row.get("smtp_use_tls"),
                    smtp_use_starttls: row.get("smtp_use_starttls"),
                    supports_oauth: row.get("supports_oauth"),
                    oauth_provider: row.get("oauth_provider"),
                }));
            }
        }

        Ok(None)
    }
}
