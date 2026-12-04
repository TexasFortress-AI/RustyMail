// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Applying a ?account=&folder=&uid= deep link once the accounts have loaded.

import React, { useEffect } from 'react';
import type { useSearchParams } from 'react-router';
import type { useToast } from '@/components/ui/use-toast';
import type { Account } from '@/types';

export interface PendingDeepLink {
  uid: number;
  folder?: string;
  accountId?: string;
}

interface DeepLinkParamsArgs {
  accountsLoading: boolean;
  accounts: Account[];
  currentAccount: Account | null;
  switchAccount: (accountId: string) => Promise<void>;
  searchParams: URLSearchParams;
  setSearchParams: ReturnType<typeof useSearchParams>[1];
  toast: ReturnType<typeof useToast>['toast'];
  deepLinkConsumedRef: React.RefObject<boolean>;
  skipNextFolderResetRef: React.RefObject<boolean>;
  setCurrentFolder: React.Dispatch<React.SetStateAction<string>>;
  setPendingDeepLink: React.Dispatch<React.SetStateAction<PendingDeepLink | null>>;
  setActiveTab: React.Dispatch<React.SetStateAction<string>>;
}

export function useDeepLinkParams({
  accountsLoading,
  accounts,
  currentAccount,
  switchAccount,
  searchParams,
  setSearchParams,
  toast,
  deepLinkConsumedRef,
  skipNextFolderResetRef,
  setCurrentFolder,
  setPendingDeepLink,
  setActiveTab,
}: DeepLinkParamsArgs) {
  // Deep link: ?account=...&folder=...&uid=... (account_id is an alias for account)
  useEffect(() => {
    if (accountsLoading || deepLinkConsumedRef.current) return;
    // Let OAuth handling win if both somehow appear together
    if (searchParams.get('oauth')) return;

    const accountParam = searchParams.get('account') || searchParams.get('account_id');
    const folderParam = searchParams.get('folder');
    const uidRaw = searchParams.get('uid');

    if (!accountParam && !folderParam && !uidRaw) return;

    deepLinkConsumedRef.current = true;

    const applyDeepLink = async () => {
      if (accountParam) {
        const match = accounts.find(
          (a) =>
            a.id === accountParam ||
            a.email_address.toLowerCase() === accountParam.toLowerCase()
        );
        if (match) {
          if (match.id !== currentAccount?.id) {
            // Only skip the INBOX reset when the deep link also specifies a folder
            if (folderParam) {
              skipNextFolderResetRef.current = true;
            }
            await switchAccount(match.id);
          }
        } else {
          toast({
            title: 'Account not found',
            description: `No account matching "${accountParam}".`,
            variant: 'destructive',
          });
        }
      }

      if (folderParam) {
        setCurrentFolder(folderParam);
      }

      if (uidRaw != null && uidRaw !== '') {
        const uid = Number.parseInt(uidRaw, 10);
        if (!Number.isNaN(uid)) {
          const matchedAccount = accountParam
            ? accounts.find(
                (a) =>
                  a.id === accountParam ||
                  a.email_address.toLowerCase() === accountParam.toLowerCase()
              )
            : undefined;
          setPendingDeepLink({
            uid,
            folder: folderParam || undefined,
            accountId: matchedAccount?.id || accountParam || undefined,
          });
          setActiveTab('email');
        } else {
          toast({
            title: 'Invalid email UID',
            description: `uid must be a number (got "${uidRaw}").`,
            variant: 'destructive',
          });
        }
      }

      // Clear deep-link params only; leave any non-deep-link params alone
      const next = new URLSearchParams(searchParams);
      next.delete('account');
      next.delete('account_id');
      next.delete('folder');
      next.delete('uid');
      setSearchParams(next, { replace: true });
    };

    void applyDeepLink();
  }, [
    accountsLoading,
    accounts,
    currentAccount?.id,
    searchParams,
    setSearchParams,
    switchAccount,
    toast,
    // Stable across renders (refs and useState setters), listed because
    // they reach this hook as arguments.
    deepLinkConsumedRef,
    skipNextFolderResetRef,
    setCurrentFolder,
    setPendingDeepLink,
    setActiveTab,
  ]);
}
