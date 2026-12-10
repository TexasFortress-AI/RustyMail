// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// use config::ConfigError;
use config::{Environment, File};
use serde::{Deserialize, Serialize};
// Remove unused import
// use std::path::Path;
use thiserror::Error;
// Remove unused env import if not needed elsewhere
use std::env;
// Remove dotenvy
// use dotenvy;
use log::warn;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceType {
    Rest,
    McpStdio,
    Sse, // Placeholder for future
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpStdioConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardConfig {
    pub enabled: bool,
    pub port: u16,
    pub path: Option<String>, // Path to static frontend files
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub interface: InterfaceType,
    pub log: LogConfig,
    pub imap_host: String,
    pub imap_port: u16,
    pub imap_user: String,
    pub imap_pass: String,
    pub rest: Option<RestConfig>, // Use Option for potentially disabled sections
    pub mcp_stdio: Option<McpStdioConfig>,
    pub sse: Option<SseConfig>,             // SSE configuration
    pub dashboard: Option<DashboardConfig>, // Dashboard configuration
    pub api_key: Option<String>,            // API key for authentication
}

impl Settings {
    pub fn new(config_path: Option<&str>) -> Result<Self, config::ConfigError> {
        // Default configuration values
        let mut config_builder = config::Config::builder()
            // Default interface value
            .set_default("interface", "rest")?
            // The single-account IMAP fields are optional: accounts come from
            // config/accounts.json, so a fresh install has none of them set.
            .set_default("imap_host", "")?
            .set_default("imap_port", 993)?
            .set_default("imap_user", "")?
            .set_default("imap_pass", "")?
            // REST defaults
            .set_default("rest.enabled", true)?
            // SSE defaults
            .set_default("sse.enabled", false)?
            // Dashboard defaults
            .set_default("dashboard.enabled", false)?
            // Log defaults
            .set_default("log.level", "info")?;

        // Add configuration from file
        if let Some(path) = config_path {
            config_builder = config_builder.add_source(File::with_name(path));
        }

        // Add environment variables with prefix
        // e.g. `RUSTYMAIL_IMAP_HOST=...` would override `imap_host`
        config_builder = config_builder.add_source(
            Environment::with_prefix("RUSTYMAIL")
                .separator("_")
                .ignore_empty(true),
        );

        // Add direct environment variables for important settings
        // e.g. `IMAP_HOST=...` would override `imap_host`
        let env_vars = [
            ("IMAP_HOST", "imap_host"),
            ("IMAP_PORT", "imap_port"),
            ("IMAP_USER", "imap_user"),
            ("IMAP_PASS", "imap_pass"),
            ("REST_HOST", "rest.host"),
            ("REST_PORT", "rest.port"),
            ("REST_ENABLED", "rest.enabled"),
            ("SSE_HOST", "sse.host"),
            ("SSE_PORT", "sse.port"),
            ("SSE_ENABLED", "sse.enabled"),
            ("DASHBOARD_ENABLED", "dashboard.enabled"),
            ("DASHBOARD_PORT", "dashboard.port"),
            ("DASHBOARD_PATH", "dashboard.path"),
        ];

        for (env_var, config_path) in &env_vars {
            if let Ok(value) = env::var(env_var) {
                // Handle special case for port which needs to be parsed to integer
                if *env_var == "IMAP_PORT"
                    || *env_var == "REST_PORT"
                    || *env_var == "SSE_PORT"
                    || *env_var == "DASHBOARD_PORT"
                {
                    if let Ok(port) = value.parse::<u16>() {
                        config_builder = config_builder.set_override(config_path, port)?;
                    } else {
                        warn!("Invalid port value in {}: {}", env_var, value);
                    }
                } else if *env_var == "DASHBOARD_ENABLED"
                    || *env_var == "REST_ENABLED"
                    || *env_var == "SSE_ENABLED"
                {
                    if let Ok(enabled) = value.parse::<bool>() {
                        config_builder = config_builder.set_override(config_path, enabled)?;
                    } else {
                        warn!("Invalid boolean value in {}: {}", env_var, value);
                    }
                } else {
                    config_builder = config_builder.set_override(config_path, value)?;
                }
            }
        }

        // Build the config and deserialize it into Settings
        config_builder.build()?.try_deserialize()
    }
}

impl Default for LogConfig {
    fn default() -> Self {
        LogConfig {
            level: "info".to_string(),
        }
    }
}

impl Default for RestConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            host: std::env::var("REST_HOST").expect("REST_HOST environment variable must be set"),
            port: std::env::var("REST_PORT")
                .expect("REST_PORT environment variable must be set")
                .parse()
                .expect("REST_PORT must be a valid port number"),
        }
    }
}

impl Default for SseConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: std::env::var("SSE_HOST").expect("SSE_HOST environment variable must be set"),
            port: std::env::var("SSE_PORT")
                .expect("SSE_PORT environment variable must be set")
                .parse()
                .expect("SSE_PORT must be a valid port number"),
        }
    }
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: std::env::var("DASHBOARD_PORT")
                .expect("DASHBOARD_PORT environment variable must be set")
                .parse()
                .expect("DASHBOARD_PORT must be a valid port number"),
            path: None,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interface: InterfaceType::Rest,
            log: LogConfig::default(),
            imap_host: std::env::var("IMAP_HOST")
                .expect("IMAP_HOST environment variable must be set"),
            imap_port: 993,
            imap_user: String::new(),
            imap_pass: String::new(),
            rest: Some(RestConfig::default()),
            mcp_stdio: Some(McpStdioConfig::default()),
            sse: Some(SseConfig::default()),
            dashboard: Some(DashboardConfig::default()),
            api_key: Some(
                std::env::var("RUSTYMAIL_API_KEY")
                    .expect("RUSTYMAIL_API_KEY environment variable must be set"),
            ),
        }
    }
}

#[derive(Error, Debug)]
pub enum SettingsError {
    #[error("Failed to load or parse configuration: {0}")]
    LoadError(#[from] config::ConfigError),
}
