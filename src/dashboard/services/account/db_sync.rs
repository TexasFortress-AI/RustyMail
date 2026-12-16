// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The database copy of accounts: credential encryption, migration and sync.

use super::*;

impl AccountService {
    /// Migrate accounts from database to file storage (one-time operation)
    pub(super) async fn migrate_accounts_from_db(&self) -> Result<(), AccountError> {
        let db = self.db()?;

        // Check if accounts table exists in database
        let table_exists = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='accounts'",
        )
        .fetch_one(db)
        .await?
            > 0;

        if !table_exists {
            debug!("No accounts table in database, skipping migration");
            return Ok(());
        }

        // Fetch accounts from database (using raw query to avoid compile-time checks)
        // Note: email_address is the primary key, no separate id column exists
        let rows = sqlx::query(
            r#"
            SELECT
                display_name, email_address, provider_type,
                imap_host, imap_port, imap_user, imap_pass, imap_use_tls,
                imap_use_starttls, smtp_host, smtp_port, smtp_user, smtp_pass,
                smtp_use_tls, smtp_use_starttls,
                oauth_provider, oauth_access_token, oauth_refresh_token, oauth_token_expiry,
                is_active, is_default
            FROM accounts
            "#,
        )
        .fetch_all(db)
        .await?;

        if rows.is_empty() {
            debug!("No accounts in database to migrate");
            return Ok(());
        }

        let account_count = rows.len();
        info!(
            "Migrating {} accounts from database to file storage",
            account_count
        );

        // Migrate each account
        // Install a complete snapshot once. A failed import leaves no partial file.
        let mut config = crate::dashboard::services::account_store::AccountsConfig::default();

        for row in rows {
            let display_name: String = row.get("display_name");
            let email_address: String = row.get("email_address");
            let provider_type: Option<String> = row.get("provider_type");
            let imap_host: String = row.get("imap_host");
            let imap_port: i64 = row.get("imap_port");
            let imap_user: String = row.get("imap_user");
            let imap_pass: String = self
                .encryption
                .decrypt(&row.get::<String, _>("imap_pass"))?;
            let imap_use_tls: i32 = row.get("imap_use_tls");
            let imap_use_starttls: i32 = row.get("imap_use_starttls");
            let smtp_host: Option<String> = row.get("smtp_host");
            let smtp_port: Option<i64> = row.get("smtp_port");
            let smtp_user: Option<String> = row.get("smtp_user");
            let smtp_pass: Option<String> = self
                .encryption
                .decrypt_opt(row.get::<Option<String>, _>("smtp_pass").as_deref())?;
            let smtp_use_tls: Option<i32> = row.get("smtp_use_tls");
            let smtp_use_starttls: Option<i32> = row.get("smtp_use_starttls");
            let is_active: i32 = row.get("is_active");
            let is_default: i32 = row.get("is_default");

            let stored_account = StoredAccount {
                display_name: display_name.clone(),
                email_address: email_address.clone(),
                provider_type,
                imap: crate::dashboard::services::account_store::ImapConfig {
                    host: imap_host,
                    port: imap_port as u16,
                    username: imap_user,
                    password: imap_pass,
                    use_tls: imap_use_tls != 0,
                    use_starttls: imap_use_starttls != 0,
                },
                smtp: smtp_host.map(
                    |host| crate::dashboard::services::account_store::SmtpConfig {
                        host,
                        port: smtp_port.unwrap_or(587) as u16,
                        username: smtp_user.unwrap_or_default(),
                        password: smtp_pass.unwrap_or_default(),
                        use_tls: smtp_use_tls.map(|v| v != 0).unwrap_or(true),
                        use_starttls: smtp_use_starttls.map(|v| v != 0).unwrap_or(true),
                    },
                ),
                oauth_provider: row.try_get("oauth_provider")?,
                oauth_access_token: self.encryption.decrypt_opt(
                    row.try_get::<Option<String>, _>("oauth_access_token")?
                        .as_deref(),
                )?,
                oauth_refresh_token: self.encryption.decrypt_opt(
                    row.try_get::<Option<String>, _>("oauth_refresh_token")?
                        .as_deref(),
                )?,
                oauth_token_expiry: row.try_get("oauth_token_expiry")?,
                is_active: is_active != 0,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            };

            config.accounts.push(stored_account);
            if is_default != 0 {
                config.default_account_id = Some(email_address);
            }
        }
        self.account_store.initialize_with(config).await?;

        info!(
            "Successfully migrated {} accounts to file storage",
            account_count
        );
        Ok(())
    }

    /// Sync accounts FROM file storage TO database cache
    pub(super) async fn sync_accounts_to_db(&self) -> Result<(), AccountError> {
        let db = self.db()?;

        // Get all accounts from file storage
        let file_accounts = self.account_store.list_accounts().await?;

        if file_accounts.is_empty() {
            debug!("No accounts in file storage to sync");
            return Ok(());
        }

        info!(
            "Syncing {} accounts from file storage to database",
            file_accounts.len()
        );

        if !self.encryption.is_enabled() {
            warn!("ENCRYPTION_MASTER_KEY not set - account credentials will be stored unencrypted in the database");
        }

        for account in file_accounts {
            // Never write plaintext credentials to the database cache
            let creds = encrypt_credentials_for_db(&account, &self.encryption)?;

            // Check if account already exists in database by email_address
            let exists = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM accounts WHERE email_address = ?",
            )
            .bind(&account.email_address)
            .fetch_one(db)
            .await?
                > 0;

            if exists {
                // Update existing account
                sqlx::query(
                    r#"
                    UPDATE accounts
                    SET display_name = ?, provider_type = ?,
                        imap_host = ?, imap_port = ?, imap_user = ?, imap_pass = ?, imap_use_tls = ?, imap_use_starttls = ?,
                        smtp_host = ?, smtp_port = ?, smtp_user = ?, smtp_pass = ?,
                        smtp_use_tls = ?, smtp_use_starttls = ?,
                        oauth_provider = ?, oauth_access_token = ?, oauth_refresh_token = ?, oauth_token_expiry = ?,
                        is_active = ?, updated_at = CURRENT_TIMESTAMP
                    WHERE email_address = ?
                    "#
                )
                .bind(&account.display_name)
                .bind(&account.provider_type)
                .bind(&account.imap.host)
                .bind(account.imap.port as i64)
                .bind(&account.imap.username)
                .bind(&creds.imap_pass)
                .bind(if account.imap.use_tls { 1 } else { 0 })
                .bind(if account.imap.use_starttls { 1 } else { 0 })
                .bind(account.smtp.as_ref().map(|s| &s.host))
                .bind(account.smtp.as_ref().map(|s| s.port as i64))
                .bind(account.smtp.as_ref().map(|s| &s.username))
                .bind(&creds.smtp_pass)
                .bind(account.smtp.as_ref().map(|s| if s.use_tls { 1 } else { 0 }))
                .bind(account.smtp.as_ref().map(|s| if s.use_starttls { 1 } else { 0 }))
                .bind(&account.oauth_provider)
                .bind(&creds.oauth_access_token)
                .bind(&creds.oauth_refresh_token)
                .bind(account.oauth_token_expiry)
                .bind(if account.is_active { 1 } else { 0 })
                .bind(&account.email_address)
                .execute(db)
                .await?;

                debug!("Updated account {} in database", account.email_address);
            } else {
                // Insert new account (email_address is the primary key)
                sqlx::query(
                    r#"
                    INSERT INTO accounts (
                        display_name, email_address, provider_type,
                        imap_host, imap_port, imap_user, imap_pass, imap_use_tls, imap_use_starttls,
                        smtp_host, smtp_port, smtp_user, smtp_pass,
                        smtp_use_tls, smtp_use_starttls,
                        oauth_provider, oauth_access_token, oauth_refresh_token, oauth_token_expiry,
                        is_active, is_default, created_at, updated_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
                    "#
                )
                .bind(&account.display_name)
                .bind(&account.email_address)
                .bind(&account.provider_type)
                .bind(&account.imap.host)
                .bind(account.imap.port as i64)
                .bind(&account.imap.username)
                .bind(&creds.imap_pass)
                .bind(if account.imap.use_tls { 1 } else { 0 })
                .bind(if account.imap.use_starttls { 1 } else { 0 })
                .bind(account.smtp.as_ref().map(|s| &s.host))
                .bind(account.smtp.as_ref().map(|s| s.port as i64))
                .bind(account.smtp.as_ref().map(|s| &s.username))
                .bind(&creds.smtp_pass)
                .bind(account.smtp.as_ref().map(|s| if s.use_tls { 1 } else { 0 }))
                .bind(account.smtp.as_ref().map(|s| if s.use_starttls { 1 } else { 0 }))
                .bind(&account.oauth_provider)
                .bind(&creds.oauth_access_token)
                .bind(&creds.oauth_refresh_token)
                .bind(account.oauth_token_expiry)
                .bind(if account.is_active { 1 } else { 0 })
                .execute(db)
                .await?;

                info!("Added account {} to database", account.email_address);
            }
        }

        info!("Successfully synced accounts to database");
        Ok(())
    }
}

/// Encrypt an account's credentials for storage in the database cache.
/// Already-encrypted values are left untouched, so this is idempotent.
pub(crate) fn encrypt_credentials_for_db(
    account: &StoredAccount,
    encryption: &CredentialEncryption,
) -> Result<DbCredentials, EncryptionError> {
    Ok(DbCredentials {
        imap_pass: encryption.encrypt_if_needed(&account.imap.password)?,
        smtp_pass: encryption.encrypt_opt(account.smtp.as_ref().map(|s| s.password.as_str()))?,
        oauth_access_token: encryption.encrypt_opt(account.oauth_access_token.as_deref())?,
        oauth_refresh_token: encryption.encrypt_opt(account.oauth_refresh_token.as_deref())?,
    })
}

/// Re-encrypt any plaintext credential values left in the `accounts` table
/// (e.g. rows written by older versions). Idempotent: values already in the
/// `ENC:v1:` format and empty/NULL values are skipped.
///
/// Returns the number of rows that were updated. Does nothing when encryption
/// is disabled (no `ENCRYPTION_MASTER_KEY`).
pub async fn reencrypt_plaintext_db_credentials(
    db: &SqlitePool,
    encryption: &CredentialEncryption,
) -> Result<usize, AccountError> {
    if !encryption.is_enabled() {
        warn!("ENCRYPTION_MASTER_KEY not set - account credentials in the database remain unencrypted");
        return Ok(0);
    }

    let rows = sqlx::query(
        "SELECT email_address, imap_pass, smtp_pass, oauth_access_token, oauth_refresh_token FROM accounts",
    )
    .fetch_all(db)
    .await?;

    let needs = |v: &Option<String>| {
        v.as_deref()
            .map(|s| !s.is_empty() && !CredentialEncryption::is_encrypted(s))
            .unwrap_or(false)
    };

    let mut updated = 0usize;
    for row in rows {
        let email: String = row.get("email_address");
        let imap_pass: Option<String> = row.get("imap_pass");
        let smtp_pass: Option<String> = row.get("smtp_pass");
        let access: Option<String> = row.get("oauth_access_token");
        let refresh: Option<String> = row.get("oauth_refresh_token");

        if !(needs(&imap_pass) || needs(&smtp_pass) || needs(&access) || needs(&refresh)) {
            continue;
        }

        sqlx::query(
            "UPDATE accounts SET imap_pass = ?, smtp_pass = ?, oauth_access_token = ?, oauth_refresh_token = ? WHERE email_address = ?",
        )
        .bind(encryption.encrypt_opt(imap_pass.as_deref())?)
        .bind(encryption.encrypt_opt(smtp_pass.as_deref())?)
        .bind(encryption.encrypt_opt(access.as_deref())?)
        .bind(encryption.encrypt_opt(refresh.as_deref())?)
        .bind(&email)
        .execute(db)
        .await?;
        updated += 1;
    }

    if updated > 0 {
        info!(
            "Encrypted plaintext credentials for {} account row(s) in the database",
            updated
        );
    }
    Ok(updated)
}
