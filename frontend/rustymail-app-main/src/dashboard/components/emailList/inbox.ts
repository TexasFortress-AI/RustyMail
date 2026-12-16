// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
import type { Email } from './types';

export type InboxView = 'classic' | 'focus';
export const viewKey = 'localmail.inbox.view';
export const rulesKey = 'localmail.inbox.senderGroups';
export const groups = ['people', 'notifications', 'newsletters'] as const;
export type Group = typeof groups[number];
export type Rules = Record<string, Group>;
export type Pages = Partial<Record<Group, number>>;
export type FocusRequest = { pages: Pages; rules: Rules; filter: string };
export interface Section {
  group: Group;
  page: number;
  page_count: number;
  count: number;
  emails: Email[];
}

export function readView(value: string | null): InboxView {
  return value === 'focus' ? 'focus' : 'classic';
}

export function readRules(value: string | null): Rules {
  try {
    const entries = Object.entries(JSON.parse(value ?? '{}') as Rules);
    return Object.fromEntries(entries.filter(([key, group]) => /^[a-f0-9]{64}$/.test(key) && groups.includes(group)));
  } catch {
    return {};
  }
}

export function updateRule(rules: Rules, key: string, group?: Group): Rules {
  const next = { ...rules };
  if (group) next[key] = group;
  else delete next[key];
  return next;
}
