// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useCallback, useState } from 'react';

const STORAGE_KEY = 'rustymail_collapsed_folders';

function stored(): string[] {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

/** Which folders of the tree are closed. Remembered on this computer. */
export function useCollapsedFolders() {
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set(stored()));
  const toggle = useCallback((path: string) => {
    setCollapsed((current) => {
      const next = new Set(current);
      if (!next.delete(path)) next.add(path);
      localStorage.setItem(STORAGE_KEY, JSON.stringify([...next]));
      return next;
    });
  }, []);
  return { collapsed, toggle };
}
