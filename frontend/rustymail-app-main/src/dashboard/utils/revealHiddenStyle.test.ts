// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//
// Text an email hides with inline styles is shown, so the owner sees
// everything an AI model reading the email sees.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { revealHiddenStyle } from './revealHiddenStyle.ts';

test('declarations that hide text are removed', () => {
  for (const hiding of [
    'display: none',
    'display:NONE !important',
    'visibility: hidden',
    'visibility: collapse',
    'opacity: 0',
    'opacity: 0.05',
    'font-size: 0',
    'font-size: 0px',
    'font-size: 1px',
    'font-size: 0.01em',
    'max-height: 0',
    'height: 0px',
    'width: 0',
    'max-width: 0',
    'line-height: 0',
    'mso-hide: all',
    'text-indent: -9999px',
    'position: absolute',
    'position: fixed',
    'clip: rect(0 0 0 0)',
    'clip-path: inset(50%)',
    'transform: scale(0)',
    'color: transparent',
    'color: rgba(0, 0, 0, 0)',
  ]) {
    assert.equal(revealHiddenStyle(`color: #333; ${hiding}; margin: 4px`), 'color: #333; margin: 4px', hiding);
  }
});

test('ordinary styling is kept', () => {
  const style = 'display: block; font-size: 14px; opacity: 0.8; height: 20px; color: #333; position: relative';
  assert.equal(revealHiddenStyle(style), style);
});

test('a style made only of hiding declarations becomes empty', () => {
  assert.equal(revealHiddenStyle('display:none;'), '');
});
