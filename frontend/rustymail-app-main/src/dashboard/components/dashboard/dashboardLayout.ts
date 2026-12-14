// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Which panes and tabs the dashboard shows. The four-pane layout puts the mail list,
// the reading pane, the assistant and the MCP tools on the Email tab. A packaged build
// can ask for the mail-first layout instead (VITE_DASHBOARD_LAYOUT=mail-first): the
// Email tab is then only mail, and the assistant and tools get a tab of their own.

export type DashboardLayout = 'four-pane' | 'mail-first';

// The value of VITE_DASHBOARD_LAYOUT that turns the mail-first layout on.
export const MAIL_FIRST_SETTING = 'mail-first';

// Anything other than the mail-first value, unset included, keeps the four panes.
export function dashboardLayout(setting: string | undefined): DashboardLayout {
  return setting?.trim().toLowerCase() === MAIL_FIRST_SETTING ? 'mail-first' : 'four-pane';
}

export interface DashboardTab {
  value: string;
  label: string;
}

export const EMAIL_TAB = 'email';
export const ASSISTANT_TAB = 'assistant';

const EMAIL: DashboardTab = { value: EMAIL_TAB, label: 'Email' };
const ASSISTANT: DashboardTab = { value: ASSISTANT_TAB, label: 'Assistant' };
const ADMIN_TABS: DashboardTab[] = [
  { value: 'accounts', label: 'Accounts' },
  { value: 'jobs', label: 'Jobs' },
  { value: 'models', label: 'Models' },
  { value: 'system', label: 'System' },
];

// The tab strip, left to right. The Assistant tab sits beside Email, the tab it
// used to share.
export function dashboardTabs(layout: DashboardLayout): DashboardTab[] {
  return layout === 'mail-first' ? [EMAIL, ASSISTANT, ...ADMIN_TABS] : [EMAIL, ...ADMIN_TABS];
}

// Whether the assistant and the MCP tools sit under the mail on the Email tab.
export function emailTabHoldsAssistant(layout: DashboardLayout): boolean {
  return layout === 'four-pane';
}

// With the assistant on its own tab, the Email and Assistant tabs both stay alive while
// hidden, as they do when they share a tab: an answer still arrives while its asker
// reads mail, and the mail list keeps its place.
export function keepsMailTabsMounted(layout: DashboardLayout): boolean {
  return layout === 'mail-first';
}

const FOUR_PANE_EMAIL_LIST_WIDTH = 50;
// The smallest share at which the list's toolbar has room for the mail count and the
// word "Compose" in a 1280-wide window (it shows them from 30.5rem, see EmailList.tsx).
const MAIL_FIRST_EMAIL_LIST_WIDTH = 44;

// The mail list's share of the width, in percent, before anyone drags the splitter.
// With the full height to itself the list needs less width and the reading pane more.
export function initialEmailListWidth(layout: DashboardLayout): number {
  return layout === 'mail-first' ? MAIL_FIRST_EMAIL_LIST_WIDTH : FOUR_PANE_EMAIL_LIST_WIDTH;
}
