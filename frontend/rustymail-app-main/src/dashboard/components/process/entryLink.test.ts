// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ENTRY_PARAM, entryFromParam } from './entryLink.ts';

test('a link names its entry by number', () => {
  assert.equal(ENTRY_PARAM, 'entry');
  assert.equal(entryFromParam('12'), 12);
  assert.equal(entryFromParam(new URLSearchParams('?tab=accounts&entry=7').get(ENTRY_PARAM)), 7);
});

test('anything that is not an entry number opens nothing', () => {
  for (const value of [null, '', '0', '-3', '1.5', '12abc', ' 12', '1e3', '99999999999999999999']) {
    assert.equal(entryFromParam(value), null, String(value));
  }
});
