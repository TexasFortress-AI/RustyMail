// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The email list's two queries: one page of cached emails, and the account's cached folders.

import { useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import type { Account } from '../../../types';
import type { EmailListResponse, CachedFoldersResponse } from './types';

interface UseEmailListQueriesArgs {
  currentAccount: Account | null;
  currentFolder: string;
  currentPage: number;
  pageSize: number;
}

export function useEmailListQueries({
  currentAccount,
  currentFolder,
  currentPage,
  pageSize,
}: UseEmailListQueriesArgs) {
  const { data, isLoading, error, refetch, isFetching } = useQuery<EmailListResponse>({
    queryKey: ['emails', currentAccount?.id, currentFolder, currentPage],
    queryFn: async () => {
      if (!currentAccount) {
        throw new Error('No account selected');
      }
      const offset = (currentPage - 1) * pageSize;
      const response = await authFetch(
        `${API_BASE_URL}/dashboard/emails?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&limit=${pageSize}&offset=${offset}`
      );
      if (!response.ok) {
        throw new Error('Failed to fetch emails');
      }
      return response.json();
    },
    enabled: !!currentAccount,
    // Poll every 5 seconds for Outbox (to catch rapid changes), 30 seconds for other folders
    refetchInterval: currentFolder === 'INBOX.Outbox' ? 5000 : 30000,
  });

  // Fetch available folders from local cache (no IMAP connection needed)
  const { data: foldersData, isLoading: foldersLoading, error: foldersError, refetch: refetchFolders } = useQuery<CachedFoldersResponse>({
    queryKey: ['cached-folders', currentAccount?.id],
    queryFn: async () => {
      if (!currentAccount) {
        throw new Error('No account selected');
      }

      const response = await authFetch(
        `${API_BASE_URL}/dashboard/cached-folders?account_id=${encodeURIComponent(currentAccount.id)}`
      );

      if (!response.ok) {
        throw new Error('Failed to fetch cached folders');
      }
      return response.json();
    },
    enabled: !!currentAccount,
    staleTime: 5 * 60 * 1000, // Cache for 5 minutes
  });

  return {
    data,
    isLoading,
    error,
    refetch,
    isFetching,
    foldersData,
    foldersLoading,
    foldersError,
    refetchFolders,
  };
}
