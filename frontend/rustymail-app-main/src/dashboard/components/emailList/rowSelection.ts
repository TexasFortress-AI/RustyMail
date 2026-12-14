// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// How a row of the email list looks, depending on whether it is the mail open in
// the reading pane.

// Rows sit flush against each other like a desktop mail list: one divider line under
// each (the last leaves it to the pager's own top line), not a bordered card per mail.
// border-l-2 keeps room for the selected row's marker, so selecting never shifts the text.
// select-none: a double click opens the preview, and must not also select a word of the row.
const ROW_BASE = 'group border-b last:border-b-0 border-l-2 border-border px-3 py-1.5 cursor-pointer select-none transition-colors';
const ROW_SELECTED = 'bg-accent border-l-primary';
const ROW_UNSELECTED = 'border-l-transparent hover:bg-muted';

// The selected row keeps its highlight when the mouse leaves it; the others only
// answer to hover. A row never carries both, so hovering cannot hide the selection.
export function emailRowClassName(isSelected: boolean): string {
  return `${ROW_BASE} ${isSelected ? ROW_SELECTED : ROW_UNSELECTED}`;
}

// The move and delete buttons leave the whole line to the subject until the mouse is
// over the row or the keyboard is on one of them. They are clipped, never display:none,
// so Tab still reaches them, and focus on either brings both back into the line.
export const ROW_BUTTONS_CLASS_NAME =
  'flex items-center gap-1 flex-shrink-0 sr-only group-hover:not-sr-only group-has-[:focus-visible]:not-sr-only';

// A ring in the theme's colour marks the button the keyboard is on.
export const ROW_BUTTON_FOCUS_CLASS_NAME = 'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
