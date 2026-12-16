// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Deep links: select an email by UID once the matching account and folder have loaded.

import { useEffect } from 'react';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { useToast } from '../../../hooks/use-toast';
import type { Account } from '../../../types';
import { NOT_IN_A_LIST, type Email, type EmailListResponse, type EmailContext } from './types';

interface UseDeepLinkSelectArgs {
  pendingSelectUid: number | null;
  pendingSelectFolder: string | undefined;
  pendingSelectAccountId: string | undefined;
  onPendingSelectConsumed: (() => void) | undefined;
  onEmailSelect: (context: EmailContext | undefined) => void | undefined;
  currentAccount: Account | null;
  currentFolder: string;
  currentPage: number;
  pageSize: number;
  data: EmailListResponse | undefined;
  setSelectedEmail: (email: Email | null) => void;
  setCurrentPage: (page: number) => void;
  toast: ReturnType<typeof useToast>['toast'];
}

export function useDeepLinkSelect({
  pendingSelectUid,
  pendingSelectFolder,
  pendingSelectAccountId,
  onPendingSelectConsumed,
  onEmailSelect,
  currentAccount,
  currentFolder,
  currentPage,
  pageSize,
  data,
  setSelectedEmail,
  setCurrentPage,
  toast,
}: UseDeepLinkSelectArgs) {
  // Deep-link: select email by UID once list data is available for this account/folder.
  // If the UID is not on the current page, fetch it via get_email_by_uid and select it.
  useEffect(() => {
    if (pendingSelectUid == null || !currentAccount || !data) return;
    // Wait until account/folder match the deep-link targets (avoids selecting against stale list)
    if (pendingSelectAccountId && currentAccount.id !== pendingSelectAccountId) return;
    if (pendingSelectFolder && currentFolder !== pendingSelectFolder) return;

    let cancelled = false;

    const selectByUid = async () => {
      const offset = (currentPage - 1) * pageSize;
      const idx = data.emails.findIndex((e) => e.uid === pendingSelectUid);
      if (idx >= 0) {
        if (cancelled) return;
        const email = data.emails[idx];
        const emailIndex = data.sections ? NOT_IN_A_LIST : offset + idx;
        setSelectedEmail(email);
        onEmailSelect?.({ uid: email.uid, message_id: email.message_id, index: emailIndex });
        onPendingSelectConsumed?.();
        return;
      }

      // Not on this page — fetch the specific email, then try to jump to its page.
      try {
        const response = await authFetch(`${API_BASE_URL}/dashboard/mcp/execute`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
          },
          body: JSON.stringify({
            tool: 'get_email_by_uid',
            parameters: {
              uid: pendingSelectUid,
              folder: currentFolder,
              account_id: currentAccount.id,
            },
          }),
        });
        if (!response.ok) {
          throw new Error(`Failed to fetch email UID ${pendingSelectUid}`);
        }
        const result = await response.json();
        const fetched = (result?.data ?? result) as Email | null;
        if (cancelled) return;
        if (!fetched || typeof fetched.uid !== 'number') {
          toast({
            title: 'Email not found',
            description: `No email with UID ${pendingSelectUid} in ${currentFolder}.`,
            variant: 'destructive',
          });
          onPendingSelectConsumed?.();
          return;
        }

        setSelectedEmail(fetched);
        if (data.sections) {
          onEmailSelect?.({ uid: fetched.uid, message_id: fetched.message_id ?? null, index: NOT_IN_A_LIST });
          onPendingSelectConsumed?.();
          return;
        }
        // EmailBody resolves by uid; index is best-effort until we locate the page.
        onEmailSelect?.({
          uid: fetched.uid,
          message_id: fetched.message_id ?? null,
          index: NOT_IN_A_LIST,
        });

        // Binary-search pages (list is UID descending) so the row is visible.
        const total = data.count || 0;
        if (total > 0) {
          let lo = 1;
          let hi = Math.max(1, Math.ceil(total / pageSize));
          let foundPage: number | null = null;
          while (lo <= hi) {
            const mid = Math.floor((lo + hi) / 2);
            const midOffset = (mid - 1) * pageSize;
            const pageResp = await authFetch(
              `${API_BASE_URL}/dashboard/emails?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&limit=${pageSize}&offset=${midOffset}`
            );
            if (!pageResp.ok) break;
            const pageData = (await pageResp.json()) as EmailListResponse;
            if (cancelled) return;
            const pageIdx = pageData.emails.findIndex((e) => e.uid === pendingSelectUid);
            if (pageIdx >= 0) {
              foundPage = mid;
              const emailIndex = midOffset + pageIdx;
              onEmailSelect?.({
                uid: pageData.emails[pageIdx].uid,
                message_id: pageData.emails[pageIdx].message_id,
                index: emailIndex,
              });
              break;
            }
            if (pageData.emails.length === 0) break;
            const maxUid = Math.max(...pageData.emails.map((e) => e.uid));
            const minUid = Math.min(...pageData.emails.map((e) => e.uid));
            if (pendingSelectUid > maxUid) {
              hi = mid - 1; // higher UIDs are on earlier pages
            } else if (pendingSelectUid < minUid) {
              lo = mid + 1;
            } else {
              // UID gap on this page — stop searching
              break;
            }
          }
          if (foundPage != null && foundPage !== currentPage) {
            setCurrentPage(foundPage);
          }
        }

        onPendingSelectConsumed?.();
      } catch (err) {
        if (cancelled) return;
        console.error('Deep-link email select failed:', err);
        toast({
          title: 'Failed to open email',
          description: err instanceof Error ? err.message : 'Unknown error',
          variant: 'destructive',
        });
        onPendingSelectConsumed?.();
      }
    };

    void selectByUid();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pendingSelectUid, pendingSelectFolder, pendingSelectAccountId, data, currentAccount?.id, currentFolder, currentPage]);
}
