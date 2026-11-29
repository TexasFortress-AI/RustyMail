// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/accountFormFill.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { withEmailAddress, withDiscovered, suggestedSmtpHost, type ServerFields } from './accountFormFill.ts';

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

test('the SMTP server is suggested from the IMAP server', () => {
  assert.equal(suggestedSmtpHost('imap.gmail.com'), 'smtp.gmail.com');
  assert.equal(suggestedSmtpHost(' IMAP.Example.org '), 'smtp.example.org');
  assert.equal(suggestedSmtpHost('mail.example.org'), null);
  assert.equal(suggestedSmtpHost(''), null);
  assert.equal(suggestedSmtpHost('imap.'), null);
});
