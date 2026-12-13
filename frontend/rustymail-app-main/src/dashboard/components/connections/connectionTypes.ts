// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Another app this one talks to, as GET /connections answers it. The token is
// never part of it: it goes in once and stays on the server.
export interface AppConnection {
  // What the server calls the app, e.g. todo_tooling.
  app: string;
  name: string;
  what_it_does: string;
  // Whether the app is in use. Off until turned on here; the server remembers it.
  enabled: boolean;
  connected: boolean;
  // Where it was connected: on this screen, or where the server is started.
  set_in: 'dashboard' | 'settings' | null;
  // Where the app is reached, or would be if it were connected now.
  url: string;
  connected_at: string | null;
  checked_at: string | null;
  // What the last try said, if it failed.
  last_error: string | null;
}

export interface ConnectInput {
  app: string;
  url: string;
  token: string;
}
