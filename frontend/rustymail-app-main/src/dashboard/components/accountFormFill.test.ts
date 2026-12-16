// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/accountFormFill.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isGoogleMail, discoveryDomain, accountDraft, changedFields, withEmailAddress, withDiscovered, suggestedSmtpHost, discoveredAccountName, microsoftSetupMessage, MICROSOFT_SETUP_ON_SERVER, formFor, asSignInAccount, MICROSOFT_PROVIDER, microsoftSignInPending, type ServerFields } from './accountFormFill.ts';
import type { Account } from '../../types';

const empty: ServerFields = {
  email_address: '', imap_host: '', imap_port: 993, imap_user: '', imap_use_tls: true, imap_use_starttls: false,
  smtp_host: '', smtp_port: 465, smtp_user: '', smtp_use_tls: true, smtp_use_starttls: false,
};

test('usernames follow the email address as it is typed, not just its first letter', () => {
  let form = empty;
  for (const prefix of ['f', 'f3', 'f3llowtraveler@gmail.com']) form = withEmailAddress(form, prefix);
  assert.equal(form.imap_user, 'f3llowtraveler@gmail.com');
  assert.equal(form.smtp_user, 'f3llowtraveler@gmail.com');
});

test('a username the user edited stops following the email address', () => {
  let form = withEmailAddress(empty, 'me@example.test');
  form = { ...form, imap_user: 'me' };
  form = withEmailAddress(form, 'me@example.org');
  assert.equal(form.imap_user, 'me', 'kept');
  assert.equal(form.smtp_user, 'me@example.org', 'still following');
});

test('auto-discovery never overwrites a server the user filled in', () => {
  const typed = { ...withEmailAddress(empty, 'me@gmail.com'), smtp_host: 'smtp.gmail.com', smtp_port: 465, smtp_use_tls: true, smtp_use_starttls: false };
  const found = { imap_host: 'imap.gmail.com', imap_port: 993, smtp_host: 'smtp.gmail.com', smtp_port: 587, smtp_use_tls: false, smtp_use_starttls: true };
  const form = withDiscovered(typed, found);
  assert.equal(form.imap_host, 'imap.gmail.com', 'blank IMAP server filled');
  assert.equal(form.smtp_port, 465, 'typed SMTP port kept');
  assert.equal(form.smtp_use_tls, true);
  assert.equal(form.smtp_use_starttls, false);
});

test('auto-discovery fills a blank SMTP server with all its settings', () => {
  const form = withDiscovered(withEmailAddress(empty, 'me@gmail.com'), { smtp_host: 'smtp.gmail.com', smtp_port: 587, smtp_use_tls: false, smtp_use_starttls: true });
  assert.deepEqual([form.smtp_host, form.smtp_port, form.smtp_use_tls, form.smtp_use_starttls], ['smtp.gmail.com', 587, false, true]);
});

test('a discovered account is named after its address unless a name was typed', () => {
  assert.equal(discoveredAccountName('', 'me@example.test'), 'me@example.test');
  assert.equal(discoveredAccountName('   ', 'me@example.test'), 'me@example.test');
  assert.equal(discoveredAccountName('Work', 'me@example.test'), 'Work');
});

test('a packaged build says where Microsoft sign-in is set up; otherwise the server settings are named', () => {
  assert.equal(microsoftSetupMessage('Open Settings, then Microsoft.'), 'Open Settings, then Microsoft.');
  assert.equal(microsoftSetupMessage(''), MICROSOFT_SETUP_ON_SERVER);
  assert.equal(microsoftSetupMessage(undefined), MICROSOFT_SETUP_ON_SERVER);
  assert.match(MICROSOFT_SETUP_ON_SERVER, /MICROSOFT_CLIENT_ID/);
});

test('the SMTP server is suggested from the IMAP server', () => {
  assert.equal(suggestedSmtpHost('imap.gmail.com'), 'smtp.gmail.com');
  assert.equal(suggestedSmtpHost(' IMAP.Example.org '), 'smtp.example.org');
  assert.equal(suggestedSmtpHost('mail.example.org'), null);
  assert.equal(suggestedSmtpHost(''), null);
  assert.equal(suggestedSmtpHost('imap.'), null);
});

test('a new account starts from a blank form with secure defaults', () => {
  const form = formFor(null);
  assert.equal(form.email_address, '');
  assert.equal(form.imap_port, 993);
  assert.equal(form.smtp_port, 465);
  assert.equal(form.imap_use_tls, true);
  assert.equal(form.validate_connection, true);
});

test('editing an account fills its settings but never its passwords', () => {
  const account = {
    id: 'a1', account_name: 'Work', email_address: 'me@example.test', provider_type: 'Custom',
    imap_host: 'imap.example.test', imap_port: 993, imap_user: 'me@example.test',
    imap_use_tls: true, imap_use_starttls: false, smtp_host: 'smtp.example.test',
    smtp_port: 465, smtp_user: 'me@example.test', smtp_use_tls: true,
    smtp_use_starttls: false, is_default: true, is_active: true,
  } as unknown as Account;
  const form = formFor(account);
  assert.equal(form.imap_host, 'imap.example.test');
  assert.equal(form.smtp_host, 'smtp.example.test');
  assert.equal(form.is_default, true);
  assert.equal(form.imap_pass, '');
  assert.equal(form.smtp_pass, '');
  assert.equal(form.validate_connection, false);
});

test('an account that signs in with Microsoft is saved without the password that was typed', () => {
  const form = { ...formFor(null), email_address: 'me@hotmail.test', imap_pass: 'typed', smtp_pass: 'typed' };
  const saved = asSignInAccount(form, MICROSOFT_PROVIDER);
  assert.equal(saved.oauth_provider, 'microsoft');
  assert.equal(saved.imap_pass, '');
  assert.equal(saved.smtp_pass, '');
  assert.equal(saved.account_name, 'me@hotmail.test');
  assert.equal(asSignInAccount({ ...form, account_name: 'Home' }, MICROSOFT_PROVIDER).account_name, 'Home');
});

test('only Microsoft accounts awaiting their first sign-in show as unfinished', () => {
  const account = { oauth_provider: MICROSOFT_PROVIDER };
  assert.equal(microsoftSignInPending(account), true);
  assert.equal(microsoftSignInPending({ ...account, oauth_token_expiry: null }), true);
  assert.equal(microsoftSignInPending({ ...account, oauth_token_expiry: 0 }), false);
  assert.equal(microsoftSignInPending({ ...account, oauth_token_expiry: 4102444800 }), false);
  assert.equal(microsoftSignInPending({ oauth_provider: 'other' }), false);
  assert.equal(microsoftSignInPending({}), false);
});

test('discovery waits for a complete address and returns only the normalized domain', () => {
  for (const incomplete of ['', 'name', '@example.test', 'name@', 'a@example', 'a@b.c', 'a@b..test', 'a@-b.test', 'a@@b.test', 'a b@b.test', 'a@b.test/path']) {
    assert.equal(discoveryDomain(incomplete), '');
  }
  assert.equal(discoveryDomain('First.Last+tag@Mail.Example.TEST'), 'mail.example.test');
});

const discovery = {
  provider_found: true, supports_oauth: false, provider_type: 'Example',
  imap_host: 'imap.example.test', smtp_host: 'smtp.example.test', smtp_port: 587,
  smtp_use_tls: false, smtp_use_starttls: true,
};

test('switching domains replaces only suggestions and keeps deliberate edits', () => {
  const address = { email_address: 'one@example.test' };
  const first = accountDraft(null, address, discovery);
  assert.equal(first.account_name, address.email_address);
  assert.equal(first.smtp_port, 587);
  const edits = changedFields(first, { ...first, account_name: 'Work', imap_user: 'custom', imap_host: 'my.host' });
  const next = { ...edits, email_address: 'two@other.test' };
  const pending = accountDraft(null, next);
  assert.equal(pending.smtp_host, '');
  assert.equal(pending.provider_type, undefined);
  assert.equal(pending.smtp_user, next.email_address);
  const second = accountDraft(null, next, { ...discovery, smtp_host: 'smtp.other.test' });
  assert.equal(second.account_name, 'Work');
  assert.equal(second.imap_host, 'my.host');
  assert.equal(second.imap_user, 'custom');
  assert.equal(second.smtp_host, 'smtp.other.test');
});

test('late discovery keeps a port and name edited while waiting and handles partial results', () => {
  const edits = { email_address: 'one@example.test', account_name: 'Work', imap_port: 999 };
  const result = accountDraft(null, edits, { ...discovery, imap_port: 993, smtp_host: undefined });
  assert.equal(result.imap_host, discovery.imap_host);
  assert.equal(result.imap_port, 999);
  assert.equal(result.account_name, 'Work');
  assert.equal(result.smtp_host, '');
});

test('Google sign-in covers Gmail and Google-hosted work addresses', () => {
  assert.ok(isGoogleMail('gmail.com', null));
  assert.ok(isGoogleMail('googlemail.com', null));
  assert.ok(isGoogleMail('work.test', { ...discovery, imap_host: 'imap.gmail.com' }));
  assert.ok(isGoogleMail('work.test', { ...discovery, oauth_provider: 'google' }));
  assert.equal(isGoogleMail('gmail.com.work.test', { ...discovery, imap_host: 'imap.gmail.com.other.test' }), false);
});
