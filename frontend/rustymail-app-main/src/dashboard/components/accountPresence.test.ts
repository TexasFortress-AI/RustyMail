// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/accountPresence.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { accountBoxState, showsMailControls } from './accountPresence.ts';

test('the account box says loading only while the list is being fetched', () => {
  assert.equal(accountBoxState(true, false), 'loading');
  assert.equal(accountBoxState(true, true), 'loading');
});

test('an empty list is "none", not loading', () => {
  assert.equal(accountBoxState(false, false), 'none');
});

test('a current account makes the box ready', () => {
  assert.equal(accountBoxState(false, true), 'ready');
});

test('mail controls are hidden only once the list is known to be empty', () => {
  assert.equal(showsMailControls(false, 0), false);
  assert.equal(showsMailControls(true, 0), true);
  assert.equal(showsMailControls(false, 1), true);
});
