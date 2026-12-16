// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Unit tests of email autodiscovery.

use super::*;

#[tokio::test]
async fn test_extract_domain() {
    let service = AutodiscoveryService::new().unwrap();
    assert_eq!(
        service.extract_domain("user@example.com").unwrap(),
        "example.com"
    );
    assert_eq!(
        service.extract_domain("test@gmail.com").unwrap(),
        "gmail.com"
    );
    assert!(service.extract_domain("invalid-email").is_err());
}

#[tokio::test]
async fn test_parse_mozilla_autoconfig() {
    let service = AutodiscoveryService::new().unwrap();

    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<clientConfig version="1.1">
  <emailProvider id="example.com" type="generic">
    <incomingServer type="imap">
      <hostname>imap.example.com</hostname>
      <port>993</port>
      <socketType>SSL</socketType>
      <username>%EMAILADDRESS%</username>
      <authentication>password-cleartext</authentication>
    </incomingServer>
    <outgoingServer type="smtp">
      <hostname>smtp.example.com</hostname>
      <port>587</port>
      <socketType>STARTTLS</socketType>
      <username>%EMAILADDRESS%</username>
      <authentication>password-cleartext</authentication>
    </outgoingServer>
  </emailProvider>
</clientConfig>"#;

    let config = service.parse_mozilla_autoconfig(xml).unwrap();
    assert_eq!(config.imap_host, "imap.example.com");
    assert_eq!(config.imap_port, 993);
    assert!(config.imap_use_tls);
    assert_eq!(config.smtp_host.unwrap(), "smtp.example.com");
    assert_eq!(config.smtp_port.unwrap(), 587);
    assert!(config.smtp_use_starttls.unwrap());
}

#[test]
fn workspace_mx_only_matches_google_servers() {
    for host in [
        "smtp.google.com.",
        "ASPMX.L.GOOGLE.COM",
        "alt2.aspmx.l.google.com",
        "aspmx3.googlemail.com",
    ] {
        assert!(super::google_mx(host));
    }
    for host in ["google.com", "mx.google.com.other.test", "mx.example.test"] {
        assert!(!super::google_mx(host));
    }
}
