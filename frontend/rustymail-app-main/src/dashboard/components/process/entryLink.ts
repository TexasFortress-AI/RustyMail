// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// A link to one entry of the Waiting-for or the Tasks list: the dashboard's
// address with ?entry=<number>. The Mac app turns its own link
// (localmail://entry/<number>) into this one.

// The query parameter that names the entry to open.
export const ENTRY_PARAM = 'entry';

// The entry a parameter value names; null when it names none.
export function entryFromParam(value: string | null): number | null {
  if (value === null || !/^[0-9]+$/.test(value)) return null;
  const id = Number(value);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}
