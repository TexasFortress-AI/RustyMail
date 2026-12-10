// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// How a row of the email list looks, depending on whether it is the mail open in
// the reading pane.

// select-none: a double click opens the preview, and must not also select a word of the row.
const ROW_BASE = 'group border rounded-lg p-3 cursor-pointer select-none transition-colors';
const ROW_SELECTED = 'bg-accent border-primary';
const ROW_UNSELECTED = 'hover:bg-muted';

// The selected row keeps its highlight when the mouse leaves it; the others only
// answer to hover. A row never carries both, so hovering cannot hide the selection.
export function emailRowClassName(isSelected: boolean): string {
  return `${ROW_BASE} ${isSelected ? ROW_SELECTED : ROW_UNSELECTED}`;
}
