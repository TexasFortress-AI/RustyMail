// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/search/answerText.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { answerParts } from './answerText.ts';

test('an answer is cut at each citation', () => {
  assert.deepEqual(answerParts('It is $6.50 [2]. Overage is billed [1].', 3), [
    { text: 'It is $6.50 ', source: null },
    { text: '2', source: 2 },
    { text: '. Overage is billed ', source: null },
    { text: '1', source: 1 },
    { text: '.', source: null },
  ]);
});

test('a citation naming several mails becomes one part for each', () => {
  assert.deepEqual(answerParts('Both say so [1, 3]', 3), [
    { text: 'Both say so ', source: null },
    { text: '1', source: 1 },
    { text: '3', source: 3 },
  ]);
});

test('brackets that name no shown mail stay text', () => {
  assert.deepEqual(answerParts('See [7] or [x].', 3), [{ text: 'See [7] or [x].', source: null }]);
});

test('an answer without citations is one part, and an empty one is none', () => {
  assert.deepEqual(answerParts('The emails do not say.', 3), [
    { text: 'The emails do not say.', source: null },
  ]);
  assert.deepEqual(answerParts('', 3), []);
});
