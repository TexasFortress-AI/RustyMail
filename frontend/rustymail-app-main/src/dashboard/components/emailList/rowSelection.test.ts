// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/emailList/rowSelection.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { emailRowClassName } from './rowSelection.ts';

const classes = (isSelected: boolean) => emailRowClassName(isSelected).split(' ');

test('the selected row is filled and marked on its left edge with theme colours', () => {
  assert.ok(classes(true).includes('bg-accent'));
  assert.ok(classes(true).includes('border-l-primary'));
  assert.equal(classes(true).includes('border-l-transparent'), false);
});

test('the selected row has no hover colour to hide its highlight', () => {
  assert.equal(classes(true).some((name) => name.startsWith('hover:')), false);
});

test('an unselected row answers to hover and is not highlighted', () => {
  assert.ok(classes(false).includes('hover:bg-muted'));
  assert.equal(classes(false).includes('bg-accent'), false);
  assert.equal(classes(false).includes('border-l-primary'), false);
  assert.ok(classes(false).includes('border-l-transparent'));
});

test('no row uses a fixed light or dark colour', () => {
  for (const isSelected of [true, false]) {
    assert.equal(/(gray|slate|white|black)/.test(emailRowClassName(isSelected)), false);
  }
});

test('both kinds of row keep the same shape', () => {
  for (const name of ['border-b', 'border-l-2', 'px-3', 'py-1.5', 'cursor-pointer', 'select-none']) {
    assert.ok(classes(true).includes(name));
    assert.ok(classes(false).includes(name));
  }
});

test('rows are divided by one line, not boxed as separate cards', () => {
  for (const isSelected of [true, false]) {
    assert.ok(classes(isSelected).includes('border-b'));
    assert.ok(classes(isSelected).includes('border-border'));
    assert.equal(classes(isSelected).includes('border'), false);
    assert.equal(classes(isSelected).some((name) => name.startsWith('rounded')), false);
  }
});
