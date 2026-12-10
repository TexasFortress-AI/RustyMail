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

// The build setting VITE_TOP_BAR_MAIL_ONLY: only "true" moves the pickers, so a
// build that does not set it keeps the top bar it has always had.
export function serverPickersPlace(mailOnlyTopBarSetting: string | undefined): ServerPickersPlace {
  return mailOnlyTopBarSetting === 'true' ? 'models-tab' : 'top-bar';
}

// The adapter, AI provider and model controls act on mail, so they stay out of the
// way until there is an account. They show while loading to avoid a flicker. When
// the pickers live in the Models tab, the top bar never shows them.
export function showsMailControls(
  loading: boolean,
  accountCount: number,
  pickersPlace: ServerPickersPlace = 'top-bar'
): boolean {
  return pickersPlace === 'top-bar' && (loading || accountCount > 0);
}
