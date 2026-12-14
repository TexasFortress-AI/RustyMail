// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/search/searchQuery.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  EMPTY_FILTERS,
  hitDate,
  isSearchActive,
  neighbourConversation,
  plainText,
  resultSummary,
  searchUrlParams,
  selectedConversation,
  senderLabel,
} from './searchQuery.ts';
import type { MailSearchResults } from './searchTypes.ts';

const results = (over: Partial<MailSearchResults>): MailSearchResults => ({
  terms: [],
  is_question: false,
  total_mails: 0,
  truncated: false,
  conversations: [],
  pending_index: 0,
  ...over,
});

const conversation = { key: 'k', matching_mails: 1, top: {} as never };

test('nothing typed and no filter means no search', () => {
  assert.equal(isSearchActive('', EMPTY_FILTERS), false);
  assert.equal(isSearchActive('   ', EMPTY_FILTERS), false);
});

test('text or any one filter starts a search', () => {
  assert.equal(isSearchActive('lien', EMPTY_FILTERS), true);
  assert.equal(isSearchActive('', { ...EMPTY_FILTERS, person: 'karen@hollis.example' }), true);
  assert.equal(isSearchActive('', { ...EMPTY_FILTERS, sinceDays: 7 }), true);
  assert.equal(isSearchActive('', { ...EMPTY_FILTERS, hasAttachment: true }), true);
  assert.equal(isSearchActive('', { ...EMPTY_FILTERS, folder: 'Jobs' }), true);
});

test('the request names only what was typed and chosen', () => {
  assert.equal(searchUrlParams(' hollis tile ', EMPTY_FILTERS).toString(), 'q=hollis+tile');
  assert.equal(
    searchUrlParams('', {
      person: 'karen@hollis.example',
      sinceDays: 30,
      hasAttachment: true,
      folder: 'Jobs/2417 Hollis',
    }).toString(),
    'person=karen%40hollis.example&since_days=30&has_attachment=true&folder=Jobs%2F2417+Hollis'
  );
});

test('the summary counts conversations and mails in the singular and the plural', () => {
  assert.equal(
    resultSummary(results({ conversations: [conversation], total_mails: 1 })),
    '1 conversation, 1 mail'
  );
  assert.equal(
    resultSummary(results({ conversations: [conversation, conversation], total_mails: 5 })),
    '2 conversations, 5 mails'
  );
  assert.equal(resultSummary(results({})), '0 conversations, 0 mails');
});

test('the summary says when more matched than was counted and when indexing is unfinished', () => {
  assert.equal(
    resultSummary(
      results({ conversations: [conversation], total_mails: 400, truncated: true, pending_index: 1200 })
    ),
    '1 conversation, 400 mails or more · still indexing 1200 mails'
  );
});

test('a result shows the time today, the day this year, and the year before that', () => {
  const now = new Date(2026, 11, 9, 15, 0);
  assert.equal(hitDate(new Date(2026, 11, 9, 8, 14).toISOString(), now), '8:14 AM');
  assert.equal(hitDate(new Date(2026, 8, 14, 10, 0).toISOString(), now), 'Sep 14');
  assert.equal(hitDate(new Date(2025, 8, 14, 10, 0).toISOString(), now), 'Sep 14, 2025');
  assert.equal(hitDate(null, now), '');
  assert.equal(hitDate('not a date', now), '');
});

test('marked parts read as their plain text', () => {
  assert.equal(
    plainText([
      { text: 'file a ', hit: false },
      { text: 'lien', hit: true },
    ]),
    'file a lien'
  );
});

test('a sender is named by name, else address, else as unknown', () => {
  assert.equal(senderLabel('Karen Hollis', 'karen@hollis.example'), 'Karen Hollis');
  assert.equal(senderLabel('  ', 'karen@hollis.example'), 'karen@hollis.example');
  assert.equal(senderLabel(null, null), 'Unknown sender');
});

const keyed = (key: string) => ({ ...conversation, key });
const three = [keyed('a'), keyed('b'), keyed('c')];

test('the best match is open until another conversation is chosen', () => {
  assert.equal(selectedConversation(three, null)?.key, 'a');
  assert.equal(selectedConversation(three, 'b')?.key, 'b');
  assert.equal(selectedConversation([], 'b'), undefined);
});

test('a chosen conversation that left the results gives way to the best match', () => {
  assert.equal(selectedConversation(three, 'gone')?.key, 'a');
});

test('the arrow keys move one conversation at a time and stop at the ends', () => {
  assert.equal(neighbourConversation(three, null, 1)?.key, 'b');
  assert.equal(neighbourConversation(three, 'b', 1)?.key, 'c');
  assert.equal(neighbourConversation(three, 'c', 1)?.key, 'c');
  assert.equal(neighbourConversation(three, 'a', -1)?.key, 'a');
  assert.equal(neighbourConversation([], null, 1), undefined);
});
