// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { canDisconnect, canSwitch, connectProblem, connectionStanding } from './connectionLogic.ts';
import type { AppConnection } from './connectionTypes.ts';

const connection = (changes: Partial<AppConnection>): AppConnection => ({
  app: 'todo_tooling',
  name: 'Todo Tooling',
  what_it_does: '',
  enabled: true,
  connected: true,
  set_in: 'dashboard',
  url: 'https://mcp.todotooling.com/mcp',
  connected_at: '2026-12-09T10:00:00Z',
  checked_at: '2026-12-09T10:00:00Z',
  last_error: null,
  ...changes,
});

test('a connection says how it stands', () => {
  assert.deepEqual(connectionStanding(connection({ connected: false, set_in: null })), {
    label: 'Not connected',
    tone: 'off',
  });
  assert.deepEqual(connectionStanding(connection({})), { label: 'Connected', tone: 'working' });
  assert.deepEqual(connectionStanding(connection({ last_error: 'Todo Tooling refused: the token was not accepted' })), {
    label: 'Connected, but not working',
    tone: 'problem',
    detail: 'Todo Tooling refused: the token was not accepted',
  });
});

test('an address and token are tried only when they can work', () => {
  assert.equal(connectProblem('https://mcp.todotooling.com/mcp', ' made-up '), null);
  assert.equal(connectProblem('http://127.0.0.1:9553/mcp', 'made-up'), null);
  assert.equal(connectProblem('https://mcp.todotooling.com/mcp', '  '), 'Enter the token.');
  assert.equal(connectProblem('mcp.todotooling.com', 'made-up'), 'Enter the address in full, starting with https://');
  assert.equal(connectProblem('http://mcp.todotooling.com/mcp', 'made-up'), 'The address must start with https://');
  assert.equal(connectProblem('http://localhost.example.com/mcp', 'made-up'), 'The address must start with https://');
});

test('only a connection made on the screen is removed there', () => {
  assert.equal(canDisconnect(connection({})), true);
  assert.equal(canDisconnect(connection({ set_in: 'settings' })), false);
  assert.equal(canDisconnect(connection({ connected: false, set_in: null })), false);
});

test('an app that is turned off says so, whatever connection it kept', () => {
  assert.deepEqual(connectionStanding(connection({ enabled: false, connected: false, set_in: null })), {
    label: 'Off',
    tone: 'off',
  });
  assert.deepEqual(connectionStanding(connection({ enabled: true, connected: false, set_in: null })), {
    label: 'Not connected',
    tone: 'off',
  });
});

test('an app is switched here unless the server settings name it', () => {
  assert.equal(canSwitch(connection({ set_in: 'dashboard' })), true);
  assert.equal(canSwitch(connection({ enabled: false, connected: false, set_in: null })), true);
  assert.equal(canSwitch(connection({ set_in: 'settings' })), false);
});
