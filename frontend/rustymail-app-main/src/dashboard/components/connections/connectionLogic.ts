// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the Connect screen says about a connection, apart from drawing it.

import type { AppConnection } from './connectionTypes';

export type ConnectionTone = 'working' | 'problem' | 'off';

export interface ConnectionStanding {
  label: string;
  tone: ConnectionTone;
  // What went wrong, in the other app's words.
  detail?: string;
}

export function connectionStanding(connection: AppConnection): ConnectionStanding {
  if (!connection.enabled) return { label: 'Off', tone: 'off' };
  if (!connection.connected) return { label: 'Not connected', tone: 'off' };
  if (connection.last_error) return { label: 'Connected, but not working', tone: 'problem', detail: connection.last_error };
  return { label: 'Connected', tone: 'working' };
}

const LOCAL_HOSTS = ['localhost', '127.0.0.1', '[::1]'];

// Why the address and token cannot be tried yet; null when they can. The server
// checks the same and has the last word.
export function connectProblem(url: string, token: string): string | null {
  if (!token.trim()) return 'Enter the token.';
  let address: URL;
  try {
    address = new URL(url.trim());
  } catch {
    return 'Enter the address in full, starting with https://';
  }
  const isLocal = address.protocol === 'http:' && LOCAL_HOSTS.includes(address.hostname);
  if (address.protocol !== 'https:' && !isLocal) return 'The address must start with https://';
  return null;
}

// Whether the app can be turned on and off here. One named in the server's
// settings is on for as long as it is named there.
export function canSwitch(connection: AppConnection): boolean {
  return connection.set_in !== 'settings';
}

// Whether the connection can be removed here. One from the server's settings is
// changed where the server is started.
export function canDisconnect(connection: AppConnection): boolean {
  return connection.set_in === 'dashboard';
}
