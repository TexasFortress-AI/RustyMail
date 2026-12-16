// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EMPTY_DETAILS, estimateProblem, qualitiesFrom, qualityLabels, tagsFrom } from './taskDetails.ts';

test('tags are split at commas and tidied', () => {
  assert.deepEqual(tagsFrom(' Phone, Hollis ,, '), ['Phone', 'Hollis']);
  assert.deepEqual(tagsFrom('  '), []);
});

test('an estimate is a whole number of minutes, or left out', () => {
  assert.equal(estimateProblem(''), null);
  assert.equal(estimateProblem('45'), null);
  assert.equal(estimateProblem('0'), 'The estimate is a whole number of minutes.');
  assert.equal(estimateProblem('1.5'), 'The estimate is a whole number of minutes.');
  assert.equal(estimateProblem('an hour'), 'The estimate is a whole number of minutes.');
});

test('only what was set is sent, and nothing when nothing was', () => {
  assert.equal(qualitiesFrom(EMPTY_DETAILS), undefined);
  assert.equal(qualitiesFrom({ ...EMPTY_DETAILS, notes: 'A description is not a quality', gain: '  ' }), undefined);
  assert.deepEqual(
    qualitiesFrom({
      notes: '',
      plannedOn: '2026-12-14',
      flagged: true,
      energy: 'high',
      estimate: ' 45 ',
      tags: 'Phone, Hollis',
      gain: ' The kitchen stays on schedule ',
    }),
    {
      planned_on: '2026-12-14',
      flagged: true,
      energy: 'high',
      estimate_minutes: 45,
      tags: ['Phone', 'Hollis'],
      gain: 'The kitchen stays on schedule',
    }
  );
  assert.deepEqual(qualitiesFrom({ ...EMPTY_DETAILS, estimate: 'soon', energy: 'low' }), { energy: 'low' });
});

test('qualities read as a few words each', () => {
  assert.deepEqual(qualityLabels({}), []);
  assert.deepEqual(
    qualityLabels({ flagged: true, planned_on: '2026-12-14', energy: 'high', estimate_minutes: 45, tags: ['Phone'], gain: 'x' }),
    ['Flagged', 'Planned 2026-12-14', 'High energy', '45 min', '#Phone']
  );
  assert.deepEqual(qualityLabels({ estimate_minutes: 120 }), ['2 h']);
  assert.deepEqual(qualityLabels({ estimate_minutes: 95 }), ['1 h 35 min']);
});
