// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// How the Add Account form fills fields for you without overwriting what you
// typed: usernames follow the email address until you edit them, auto-discovery
// fills only a server you left blank, and the SMTP server is suggested from the
// IMAP server. Pure functions, so they are tested on their own.

import type { Account, AccountFormData, AutoConfigResult } from '../../types';

export interface ServerFields {
  email_address: string;
  imap_host: string;
  imap_port: number;
  imap_user: string;
  imap_use_tls: boolean;
  imap_use_starttls: boolean;
  smtp_host?: string;
  smtp_port?: number;
  smtp_user?: string;
  smtp_use_tls?: boolean;
  smtp_use_starttls?: boolean;
}

export interface Discovered {
  imap_host?: string;
  imap_port?: number;
  imap_use_tls?: boolean;
  imap_use_starttls?: boolean;
  smtp_host?: string;
  smtp_port?: number;
  smtp_use_tls?: boolean;
  smtp_use_starttls?: boolean;
}

const blank = (value: string | undefined) => !value || !value.trim();

/// A username still following the email address: empty, or equal to it.
const follows = (user: string | undefined, email: string) => blank(user) || user === email;

/// The new email address; each username follows it until the user edits it.
export function withEmailAddress<T extends ServerFields>(prev: T, email: string): T {
  return {
    ...prev,
    email_address: email,
    imap_user: follows(prev.imap_user, prev.email_address) ? email : prev.imap_user,
    smtp_user: follows(prev.smtp_user, prev.email_address) ? email : prev.smtp_user,
  };
}

/// Auto-discovered settings fill a server only where its host is blank; a
/// server the user filled in keeps all its settings (host, port, TLS).
export function withDiscovered<T extends ServerFields>(prev: T, found: Discovered): T {
  const next = { ...prev };
  if (blank(prev.imap_host) && found.imap_host) {
    next.imap_host = found.imap_host;
    next.imap_port = found.imap_port || prev.imap_port;
    next.imap_use_tls = found.imap_use_tls ?? prev.imap_use_tls;
    next.imap_use_starttls = found.imap_use_starttls ?? prev.imap_use_starttls;
  }
  if (blank(prev.smtp_host) && found.smtp_host) {
    next.smtp_host = found.smtp_host;
    next.smtp_port = found.smtp_port || prev.smtp_port;
    next.smtp_use_tls = found.smtp_use_tls ?? prev.smtp_use_tls;
    next.smtp_use_starttls = found.smtp_use_starttls ?? prev.smtp_use_starttls;
  }
  if (blank(prev.imap_user)) next.imap_user = prev.email_address;
  if (blank(prev.smtp_user)) next.smtp_user = prev.email_address;
  return next;
}

/// A discovered account is named after its address unless the user typed a name.
/// The server's label for how the settings were found ("Auto-discovered") is not a name.
export function discoveredAccountName(typedName: string, emailAddress: string): string {
  return blank(typedName) ? emailAddress : typedName;
}

/// What someone is told when the server has no Microsoft sign-in set up.
export const MICROSOFT_SETUP_ON_SERVER =
  'Microsoft sign-in is not set up yet. Set MICROSOFT_CLIENT_ID and OAUTH_REDIRECT_BASE_URL on the server, then restart it.';

/// A packaged build says where its own settings are; otherwise the server's are named.
export function microsoftSetupMessage(packagedHint: string | undefined): string {
  return blank(packagedHint) ? MICROSOFT_SETUP_ON_SERVER : (packagedHint as string).trim();
}

/// The SMTP server most providers pair with an IMAP server ("imap.x" ->
/// "smtp.x"), or null when there is nothing to suggest.
export function suggestedSmtpHost(imapHost: string | undefined): string | null {
  const host = (imapHost || '').trim().toLowerCase();
  return host.startsWith('imap.') && host.length > 'imap.'.length ? `smtp.${host.slice(5)}` : null;
}

/** The form for editing `account`, or a blank Add Account form. Passwords
 * always start empty: a stored password is never put back in the form. */
export function formFor(account: Account | null | undefined): AccountFormData {
  if (!account) {
    return {
      account_name: '',
      email_address: '',
      provider_type: undefined,
      imap_host: '',
      imap_port: 993,
      imap_user: '',
      imap_pass: '',
      imap_use_tls: true,
      imap_use_starttls: false,
      smtp_host: '',
      smtp_port: 465,
      smtp_user: '',
      smtp_pass: '',
      smtp_use_tls: true,
      smtp_use_starttls: false,
      is_default: false,
      validate_connection: true,
    };
  }
  return {
    account_name: account.account_name,
    email_address: account.email_address,
    provider_type: account.provider_type,
    imap_host: account.imap_host,
    imap_port: account.imap_port,
    imap_user: account.imap_user,
    imap_pass: '',
    imap_use_tls: account.imap_use_tls,
    imap_use_starttls: account.imap_use_starttls,
    smtp_host: account.smtp_host,
    smtp_port: account.smtp_port,
    smtp_user: account.smtp_user,
    smtp_pass: '',
    smtp_use_tls: account.smtp_use_tls,
    smtp_use_starttls: account.smtp_use_starttls,
    is_default: account.is_default,
    validate_connection: false,
  };
}

/** The `oauth_provider` of an account that signs in with Microsoft. */
export const MICROSOFT_PROVIDER = 'microsoft';

/** The first successful Microsoft callback sets the expiry. Even an expired
 * token means that sign-in completed at least once. */
export function microsoftSignInPending(account: Pick<Account, 'oauth_provider' | 'oauth_token_expiry'>): boolean {
  return account.oauth_provider === MICROSOFT_PROVIDER && account.oauth_token_expiry == null;
}

/**
 * The form as it is saved for an account that signs in with its provider instead of a
 * password: no password is stored, and the name falls back to the address.
 */
export function asSignInAccount(form: AccountFormData, provider: string): AccountFormData {
  return {
    ...form,
    account_name: form.account_name || form.email_address,
    imap_pass: '',
    smtp_pass: '',
    oauth_provider: provider,
  };
}

/** Wait for a complete public mail domain. Never send the mailbox name. */
export function discoveryDomain(address: string): string {
  const parts = address.trim().split('@');
  if (parts.length !== 2 || !/^[a-z0-9.!#$%&'*+/=?^_`{|}~-]+$/i.test(parts[0])
      || parts[0].startsWith('.') || parts[0].endsWith('.') || parts[0].includes('..')) return '';
  const domain = parts[1].toLowerCase();
  const labels = domain.split('.');
  if (domain.length > 253 || labels.length < 2 || !/^[a-z]{2,}$|^xn--[a-z0-9-]+$/.test(labels[labels.length - 1])) return '';
  return labels.every(label => /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(label)) ? domain : '';
}

/** Keep suggestions separate from user edits. Changing the domain drops
 * the old provider immediately, even if its lookup is still pending. */
export function accountDraft(account: Account | null | undefined, edits: Partial<AccountFormData>, found?: AutoConfigResult): AccountFormData {
  if (account) return { ...formFor(account), ...edits };
  const base = withEmailAddress(formFor(null), edits.email_address || '');
  if (!found?.imap_host) return { ...base, ...edits };
  const settings = withDiscovered(base, {
    ...found,
    imap_host: edits.imap_host ? undefined : found.imap_host,
    smtp_host: edits.smtp_host ? undefined : found.smtp_host,
  });
  return {
    ...settings,
    provider_type: found.provider_type,
    account_name: discoveredAccountName('', base.email_address),
    ...edits,
  };
}

/** The tabs emit a whole form. Only fields the user changed belong to the
 * draft, otherwise suggestions become permanent after the first keystroke. */
export function changedFields(before: AccountFormData, after: AccountFormData): Partial<AccountFormData> {
  return Object.fromEntries(Object.entries(after).filter(([key, value]) => before[key as keyof AccountFormData] !== value));
}

export function isGoogleMail(domain: string, result: AutoConfigResult | null): boolean {
  const host = result?.imap_host?.toLowerCase();
  return domain === 'gmail.com' || domain === 'googlemail.com' || result?.oauth_provider === 'google'
    || host === 'imap.gmail.com' || host === 'imap.googlemail.com';
}
