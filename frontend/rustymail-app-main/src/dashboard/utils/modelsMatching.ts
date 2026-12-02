// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/** Models whose name contains the query, ignoring case; all when it is blank. */
export function modelsMatching(models: string[] | undefined, query: string): string[] {
  if (!models) return [];
  if (!query.trim()) return models;
  const wanted = query.toLowerCase();
  return models.filter((model) => model.toLowerCase().includes(wanted));
}
