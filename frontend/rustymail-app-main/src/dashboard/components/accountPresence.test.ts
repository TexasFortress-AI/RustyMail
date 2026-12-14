// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/accountPresence.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { accountBoxState, serverPickersPlace, showsMailControls } from './accountPresence.ts';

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

test('the pickers stay in the top bar unless the build setting is exactly "true"', () => {
  assert.equal(serverPickersPlace(undefined), 'top-bar');
  assert.equal(serverPickersPlace(''), 'top-bar');
  assert.equal(serverPickersPlace('false'), 'top-bar');
  assert.equal(serverPickersPlace('1'), 'top-bar');
  assert.equal(serverPickersPlace('true'), 'models-tab');
});

test('with the pickers in the top bar, mail controls follow the account list as before', () => {
  assert.equal(showsMailControls(false, 0, 'top-bar'), false);
  assert.equal(showsMailControls(true, 0, 'top-bar'), true);
  assert.equal(showsMailControls(false, 1, 'top-bar'), true);
});

test('with the pickers in the Models tab, the top bar never shows mail controls', () => {
  assert.equal(showsMailControls(false, 0, 'models-tab'), false);
  assert.equal(showsMailControls(true, 0, 'models-tab'), false);
  assert.equal(showsMailControls(false, 3, 'models-tab'), false);
});
