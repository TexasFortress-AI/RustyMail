// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the top bar shows depending on whether any mail account exists yet.

export type AccountBoxState = 'loading' | 'none' | 'ready';

// "Loading" only while the list is being fetched. An empty list is its own state,
// so a new install does not say "Loading..." forever.
export function accountBoxState(loading: boolean, hasCurrentAccount: boolean): AccountBoxState {
  if (loading) return 'loading';
  return hasCurrentAccount ? 'ready' : 'none';
}

// Where the adapter, AI provider and model pickers live. Upstream's dashboard keeps
// them in the top bar; a packaged mail app moves them to the Models tab.
export type ServerPickersPlace = 'top-bar' | 'models-tab';

// The adapter, AI provider and model controls act on mail, so they stay out of the
// way until there is an account. They show while loading to avoid a flicker.
export function showsMailControls(loading: boolean, accountCount: number): boolean {
  return loading || accountCount > 0;
}
