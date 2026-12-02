// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useEffect, useState } from 'react';

/** How often "5m ago" style labels move on. */
export const TIME_AGO_REFRESH_MS = 60_000;

/** The current time, refreshed every `intervalMs`. Labels such as "5m ago"
 * read it instead of calling Date.now() during render, which is impure. */
export function useNow(intervalMs: number = TIME_AGO_REFRESH_MS): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(timer);
  }, [intervalMs]);
  return now;
}
