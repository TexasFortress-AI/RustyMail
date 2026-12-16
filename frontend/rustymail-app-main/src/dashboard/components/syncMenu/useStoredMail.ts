// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import type { StoredMail } from './storedMail';

export const STORED_MAIL_QUERY_KEY = 'stored-mail';

/**
 * How much mail is stored on this computer for the account and its open folder.
 *
 * Asks again every time the component using it appears. The sync menu's content only
 * exists while the menu is open, so each opening shows the current figures, and the
 * first opening after a sync shows what that sync brought in.
 */
export function useStoredMail(accountId: string | undefined, folder: string) {
  return useQuery<StoredMail>({
    queryKey: [STORED_MAIL_QUERY_KEY, accountId, folder],
    queryFn: async () => {
      const params = new URLSearchParams({ account_id: accountId ?? '', folder });
      const response = await authFetch(`${API_BASE_URL}/dashboard/sync/storage?${params}`);
      if (!response.ok) {
        throw new Error('Failed to read how much mail is stored');
      }
      return response.json();
    },
    enabled: !!accountId,
    refetchOnMount: 'always',
  });
}
