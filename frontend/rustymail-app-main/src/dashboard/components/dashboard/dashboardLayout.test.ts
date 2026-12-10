// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/dashboard/dashboardLayout.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  CONNECT,
  DEVELOPER_TABS,
  RAIL_TABS,
  dashboardLayout,
  dashboardTabs,
  isDeveloperTab,
  startTab,
  usesRail,
  emailTabHoldsAssistant,
  initialEmailListWidth,
  keepsMailTabsMounted,
} from './dashboardLayout.ts';

const labels = (layout: ReturnType<typeof dashboardLayout>) =>
  dashboardTabs(layout).map((tab) => tab.label);

test('without the setting the dashboard keeps its four panes', () => {
  assert.equal(dashboardLayout(undefined), 'four-pane');
  assert.equal(dashboardLayout(''), 'four-pane');
});

test('a value that is not a known layout keeps the four panes', () => {
  assert.equal(dashboardLayout('true'), 'four-pane');
  assert.equal(dashboardLayout('mail'), 'four-pane');
});

test('the mail-first value turns the mail-first layout on', () => {
  assert.equal(dashboardLayout('mail-first'), 'mail-first');
  assert.equal(dashboardLayout(' Mail-First '), 'mail-first');
});

test('the four-pane layout has the five tabs it always had', () => {
  assert.deepEqual(labels('four-pane'), ['Email', 'Accounts', 'Jobs', 'Models', 'System']);
});

test('the mail-first layout adds an Assistant tab beside Email', () => {
  assert.deepEqual(labels('mail-first'), ['Email', 'Assistant', 'Accounts', 'Jobs', 'Models', 'System']);
  assert.equal(dashboardTabs('mail-first')[1].value, 'assistant');
});

test('the assistant sits on the Email tab only in the four-pane layout', () => {
  assert.equal(emailTabHoldsAssistant('four-pane'), true);
  assert.equal(emailTabHoldsAssistant('mail-first'), false);
});

test('the Email and Assistant tabs stay alive while hidden only when they are apart', () => {
  assert.equal(keepsMailTabsMounted('four-pane'), false);
  assert.equal(keepsMailTabsMounted('mail-first'), true);
});

test('the mail list starts at half the width, or 44% when it has the full height', () => {
  assert.equal(initialEmailListWidth('four-pane'), 50);
  assert.equal(initialEmailListWidth('mail-first'), 44);
});

test('the mail-first list starts narrower than the reading pane beside it', () => {
  assert.ok(initialEmailListWidth('mail-first') < 50);
});

test('the workbench value turns the workbench layout on', () => {
  assert.equal(dashboardLayout('workbench'), 'workbench');
  assert.equal(dashboardLayout(' Workbench '), 'workbench');
});

test('only the workbench layout swaps the tab strip for a rail', () => {
  assert.equal(usesRail('workbench'), true);
  assert.equal(usesRail('mail-first'), false);
  assert.equal(usesRail('four-pane'), false);
});

test('the workbench keeps mail to itself as the mail-first layout does', () => {
  assert.equal(emailTabHoldsAssistant('workbench'), false);
  assert.equal(keepsMailTabsMounted('workbench'), true);
  assert.equal(initialEmailListWidth('workbench'), initialEmailListWidth('mail-first'));
});

test('the rail leads with mail and search, and the server screens sit behind Developer', () => {
  assert.deepEqual(
    RAIL_TABS.map((tab) => tab.label),
    ['Process', 'Mail', 'Search', 'Waiting', 'Tasks']
  );
  assert.deepEqual(
    DEVELOPER_TABS.map((tab) => tab.label),
    ['Assistant', 'Accounts', 'Jobs', 'Models', 'System']
  );
  assert.equal(isDeveloperTab('models'), true);
  assert.equal(isDeveloperTab('email'), false);
  assert.equal(isDeveloperTab('search'), false);
  assert.equal(isDeveloperTab('process'), false);
});

test('the workbench opens on Process, the other layouts on the mail', () => {
  assert.equal(startTab('workbench'), 'process');
  assert.equal(startTab('mail-first'), 'email');
  assert.equal(startTab('four-pane'), 'email');
});

test('Connect has a rail entry of its own, apart from the mail screens and Developer', () => {
  assert.deepEqual(CONNECT, { value: 'connect', label: 'Connect' });
  assert.equal(RAIL_TABS.some((tab) => tab.value === CONNECT.value), false);
  assert.equal(isDeveloperTab(CONNECT.value), false);
});
