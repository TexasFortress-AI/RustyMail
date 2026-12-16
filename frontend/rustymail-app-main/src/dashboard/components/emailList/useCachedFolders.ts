// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import type { CachedFoldersResponse } from './types';

export const CACHED_FOLDERS_QUERY_KEY = 'cached-folders';
const FOLDERS_FRESH_FOR_MS = 5 * 60 * 1000;

/** The account's folders as the local cache knows them (no IMAP connection needed). */
export function useCachedFolders(accountId: string | undefined) {
  return useQuery<CachedFoldersResponse>({
    queryKey: [CACHED_FOLDERS_QUERY_KEY, accountId],
    queryFn: async () => {
      const response = await authFetch(
        `${API_BASE_URL}/dashboard/cached-folders?account_id=${encodeURIComponent(accountId ?? '')}`
      );
      if (!response.ok) {
        throw new Error('Failed to fetch cached folders');
      }
      return response.json();
    },
    enabled: !!accountId,
    staleTime: FOLDERS_FRESH_FOR_MS,
  });
}
