// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Pure helpers of the search screen: when a search runs, what it asks the server,
// and how its results read.

import { format, isSameDay, isSameYear } from 'date-fns';
import type { Conversation, MailSearchResults, SearchFilters, TextPart } from './searchTypes';

export const EMPTY_FILTERS: SearchFilters = {
  person: '',
  sinceDays: null,
  hasAttachment: false,
  folder: '',
};

// The date chip's choices.
export const SINCE_CHOICES: { days: number; label: string }[] = [
  { days: 7, label: 'Last 7 days' },
  { days: 30, label: 'Last 30 days' },
  { days: 90, label: 'Last 90 days' },
  { days: 365, label: 'Last year' },
];

// A search runs once there is text to look for or a filter to narrow by.
export function isSearchActive(text: string, filters: SearchFilters): boolean {
  return (
    text.trim() !== '' ||
    filters.person !== '' ||
    filters.sinceDays !== null ||
    filters.hasAttachment ||
    filters.folder !== ''
  );
}

// The query string for GET /search. Every account is searched, so none is named.
export function searchUrlParams(text: string, filters: SearchFilters): URLSearchParams {
  const params = new URLSearchParams();
  if (text.trim() !== '') params.set('q', text.trim());
  if (filters.person !== '') params.set('person', filters.person);
  if (filters.sinceDays !== null) params.set('since_days', String(filters.sinceDays));
  if (filters.hasAttachment) params.set('has_attachment', 'true');
  if (filters.folder !== '') params.set('folder', filters.folder);
  return params;
}

const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? '' : 's'}`;

// "2 conversations, 5 mails", with a note when the server stopped counting or is
// still indexing.
export function resultSummary(results: MailSearchResults): string {
  const counted = `${plural(results.conversations.length, 'conversation')}, ${plural(results.total_mails, 'mail')}`;
  const more = results.truncated ? ' or more' : '';
  const indexing =
    results.pending_index > 0 ? ` · still indexing ${plural(results.pending_index, 'mail')}` : '';
  return `${counted}${more}${indexing}`;
}

// A mail's date as a result row shows it: the time for today, the day for this
// year, the day and year before that.
export function hitDate(date: string | null, now: Date): string {
  if (!date) return '';
  const when = new Date(date);
  if (Number.isNaN(when.getTime())) return '';
  if (isSameDay(when, now)) return format(when, 'h:mm a');
  return format(when, isSameYear(when, now) ? 'MMM d' : 'MMM d, yyyy');
}

// The text of marked parts without the marks.
export function plainText(parts: TextPart[]): string {
  return parts.map((part) => part.text).join('');
}

// Who a mail is from, as a row names them: the name, else the address.
export function senderLabel(name: string | null, address: string | null): string {
  return name?.trim() || address?.trim() || 'Unknown sender';
}

// The conversation open in the reading pane: the chosen one while it is still among
// the results, else the best match.
export function selectedConversation(
  conversations: Conversation[],
  chosenKey: string | null
): Conversation | undefined {
  return conversations.find((conversation) => conversation.key === chosenKey) ?? conversations[0];
}

// The conversation `step` rows below (or, negative, above) the open one, stopping at
// the ends of the list.
export function neighbourConversation(
  conversations: Conversation[],
  chosenKey: string | null,
  step: number
): Conversation | undefined {
  const open = selectedConversation(conversations, chosenKey);
  if (!open) return undefined;
  const target = conversations.indexOf(open) + step;
  return conversations[Math.max(0, Math.min(conversations.length - 1, target))];
}
