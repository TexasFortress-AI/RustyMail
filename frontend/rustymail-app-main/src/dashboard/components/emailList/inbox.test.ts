// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readRules, readView, updateRule } from './inbox.ts';

test('Classic is the fallback and Focus requires a remembered choice', () => {
  for (const saved of [null, 'classic', '', 'garbage']) assert.equal(readView(saved), 'classic');
  assert.equal(readView('focus'), 'focus');
});

test('sender exceptions can be changed or reset independently', () => {
  const a = 'a'.repeat(64);
  const b = 'b'.repeat(64);
  const before = updateRule({}, a, 'notifications');
  const after = updateRule(updateRule(before, b, 'people'), a, 'newsletters');
  assert.deepEqual(readRules(JSON.stringify(after)), { [a]: 'newsletters', [b]: 'people' });
  assert.deepEqual(updateRule(after, a), { [b]: 'people' });
  assert.equal(before[a], 'notifications');
  assert.deepEqual(readRules('invalid'), {});
  assert.deepEqual(readRules(JSON.stringify({ [a]: 'junk', plain: 'people' })), {});
});
