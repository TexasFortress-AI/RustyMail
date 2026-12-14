// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/syncMenu/storedMail.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { diskSpaceLabel, formatDiskSize, formatEmailCount, storedMailLines } from './storedMail.ts';

const LOCALE = 'en-US';

test('a size reads in the unit a person would use', () => {
  assert.equal(formatDiskSize(340_000, LOCALE), '340 KB');
  assert.equal(formatDiskSize(340_000_000, LOCALE), '340 MB');
  assert.equal(formatDiskSize(1_200_000_000, LOCALE), '1.2 GB');
  assert.equal(formatDiskSize(3_400_000_000_000, LOCALE), '3.4 TB');
});

test('a size counts in thousands, as Finder does, not in 1024s', () => {
  assert.equal(formatDiskSize(1_000_000, LOCALE), '1 MB');
  assert.equal(formatDiskSize(1_048_576, LOCALE), '1 MB');
  assert.equal(formatDiskSize(1_073_741_824, LOCALE), '1.1 GB');
});

test('a size keeps one decimal only while the number is small', () => {
  assert.equal(formatDiskSize(12_440_000, LOCALE), '12.4 MB');
  assert.equal(formatDiskSize(99_940_000, LOCALE), '99.9 MB');
  assert.equal(formatDiskSize(123_400_000, LOCALE), '123 MB');
  assert.equal(formatDiskSize(2_000_000_000, LOCALE), '2 GB');
});

test('a kilobyte size is a whole number', () => {
  assert.equal(formatDiskSize(4_096, LOCALE), '4 KB');
  assert.equal(formatDiskSize(12_640, LOCALE), '13 KB');
});

test('a size that would round up to a thousand moves to the next unit', () => {
  assert.equal(formatDiskSize(999_600, LOCALE), '1 MB');
  assert.equal(formatDiskSize(999_960_000, LOCALE), '1 GB');
});

test('the largest unit goes on counting past a thousand, with separators', () => {
  assert.equal(formatDiskSize(2_500_000_000_000_000, LOCALE), '2,500 TB');
});

test('something that takes space never reads as nothing', () => {
  assert.equal(formatDiskSize(1, LOCALE), '1 KB');
  assert.equal(formatDiskSize(300, LOCALE), '1 KB');
});

test('nothing stored, or a figure that is not a size, reads as zero', () => {
  assert.equal(formatDiskSize(0, LOCALE), '0 KB');
  assert.equal(formatDiskSize(-5, LOCALE), '0 KB');
  assert.equal(formatDiskSize(Number.NaN, LOCALE), '0 KB');
});

test('a count of emails has thousands separators and the right word', () => {
  assert.equal(formatEmailCount(0, LOCALE), '0 emails');
  assert.equal(formatEmailCount(1, LOCALE), '1 email');
  assert.equal(formatEmailCount(1_600, LOCALE), '1,600 emails');
  assert.equal(formatEmailCount(1_234_567, LOCALE), '1,234,567 emails');
});

test('a disk figure for every account says so', () => {
  assert.equal(diskSpaceLabel('all_accounts'), 'Disk space (all accounts)');
  assert.equal(diskSpaceLabel('account'), 'Disk space');
});

test('the menu names the open folder, the account and the disk space, in that order', () => {
  const lines = storedMailLines(
    { folder: 'INBOX', folder_emails: 1_600, account_emails: 1_619, disk_bytes: 12_440_000, disk_scope: 'all_accounts' },
    'Inbox',
    LOCALE,
  );
  assert.deepEqual(lines, [
    { label: 'Inbox', value: '1,600 emails' },
    { label: 'This account', value: '1,619 emails' },
    { label: 'Disk space (all accounts)', value: '12.4 MB' },
  ]);
});
