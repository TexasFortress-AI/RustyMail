// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Which panes and tabs the dashboard shows. The four-pane layout puts the mail list,
// the reading pane, the assistant and the MCP tools on the Email tab. A packaged build
// can ask for the mail-first layout instead (VITE_DASHBOARD_LAYOUT=mail-first): the
// Email tab is then only mail, and the assistant and tools get a tab of their own.
// The workbench layout (VITE_DASHBOARD_LAYOUT=workbench) keeps mail-first's mail
// tab and replaces the tab strip with a rail down the left side: the screens for
// working through mail first, and the server's own screens behind "Developer".

export type DashboardLayout = 'four-pane' | 'mail-first' | 'workbench';

// The value of VITE_DASHBOARD_LAYOUT that turns the mail-first layout on.
export const MAIL_FIRST_SETTING = 'mail-first';
// The value of VITE_DASHBOARD_LAYOUT that turns the workbench layout on.
export const WORKBENCH_SETTING = 'workbench';

// Anything other than a layout's value, unset included, keeps the four panes.
export function dashboardLayout(setting: string | undefined): DashboardLayout {
  const value = setting?.trim().toLowerCase();
  if (value === WORKBENCH_SETTING) return 'workbench';
  return value === MAIL_FIRST_SETTING ? 'mail-first' : 'four-pane';
}

export interface DashboardTab {
  value: string;
  label: string;
}

export const EMAIL_TAB = 'email';
export const ASSISTANT_TAB = 'assistant';
export const SEARCH_TAB = 'search';
export const PROCESS_TAB = 'process';
export const WAITING_TAB = 'waiting';
export const TASKS_TAB = 'tasks';
export const ACCOUNTS_TAB = 'accounts';
export const CONNECT_TAB = 'connect';

const EMAIL: DashboardTab = { value: EMAIL_TAB, label: 'Email' };
const ASSISTANT: DashboardTab = { value: ASSISTANT_TAB, label: 'Assistant' };
const ADMIN_TABS: DashboardTab[] = [
  { value: ACCOUNTS_TAB, label: 'Accounts' },
  { value: 'jobs', label: 'Jobs' },
  { value: 'models', label: 'Models' },
  { value: 'system', label: 'System' },
];

// The tab strip, left to right. The Assistant tab sits beside Email, the tab it
// used to share.
export function dashboardTabs(layout: DashboardLayout): DashboardTab[] {
  return layout === 'four-pane' ? [EMAIL, ...ADMIN_TABS] : [EMAIL, ASSISTANT, ...ADMIN_TABS];
}

// Whether a rail down the left side takes the place of the tab strip, and the
// search box sits in the top bar.
export function usesRail(layout: DashboardLayout): boolean {
  return layout === 'workbench';
}

// The rail's own entries, top to bottom: the screens for working through mail.
export const RAIL_TABS: DashboardTab[] = [
  { value: PROCESS_TAB, label: 'Process' },
  { value: EMAIL_TAB, label: 'Mail' },
  { value: SEARCH_TAB, label: 'Search' },
  { value: WAITING_TAB, label: 'Waiting' },
  { value: TASKS_TAB, label: 'Tasks' },
];

// The rail's entry for the other apps this one talks to, kept apart at the foot.
export const CONNECT: DashboardTab = { value: CONNECT_TAB, label: 'Connect' };

// The screen a layout opens on. The workbench opens on the work to be done.
export function startTab(layout: DashboardLayout): string {
  return usesRail(layout) ? PROCESS_TAB : EMAIL_TAB;
}

// The screens behind the rail's "Developer" entry: the assistant with the raw
// tools, and the server's settings.
export const DEVELOPER_TABS: DashboardTab[] = [ASSISTANT, ...ADMIN_TABS];

// Whether `tab` is one of the screens behind "Developer".
export function isDeveloperTab(tab: string): boolean {
  return DEVELOPER_TABS.some((developerTab) => developerTab.value === tab);
}

// Whether the assistant and the MCP tools sit under the mail on the Email tab.
export function emailTabHoldsAssistant(layout: DashboardLayout): boolean {
  return layout === 'four-pane';
}

// With the assistant on its own tab, the Email and Assistant tabs both stay alive while
// hidden, as they do when they share a tab: an answer still arrives while its asker
// reads mail, and the mail list keeps its place.
export function keepsMailTabsMounted(layout: DashboardLayout): boolean {
  return layout !== 'four-pane';
}

const FOUR_PANE_EMAIL_LIST_WIDTH = 50;
// The smallest share at which the list's toolbar has room for the mail count and the
// word "Compose" in a 1280-wide window (it shows them from 30.5rem, see EmailList.tsx).
const MAIL_FIRST_EMAIL_LIST_WIDTH = 44;

// The mail list's share of the width, in percent, before anyone drags the splitter.
// With the full height to itself the list needs less width and the reading pane more.
export function initialEmailListWidth(layout: DashboardLayout): number {
  return layout === 'four-pane' ? FOUR_PANE_EMAIL_LIST_WIDTH : MAIL_FIRST_EMAIL_LIST_WIDTH;
}
