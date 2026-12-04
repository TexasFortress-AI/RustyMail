// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The email list's server actions: reauthorize, sync, download, delete and move.

import React from 'react';
import { API_BASE_URL } from '../../../config/api';
import { authFetch, downloadWithAuth } from '../../api/authFetch';
import { accountsApi } from '../../api/accounts';
import { useToast } from '../../../hooks/use-toast';
import type { Account } from '../../../types';
import type { Email, EmailContext } from './types';

interface UseEmailActionsArgs {
  currentAccount: Account | null;
  currentFolder: string;
  toast: ReturnType<typeof useToast>['toast'];
  refetch: () => unknown;
  selectedEmail: Email | null;
  setSelectedEmail: (email: Email | null) => void;
  onEmailSelect: (context: EmailContext | undefined) => void | undefined;
  setFolderMovePopup: (popup: { email: Email; x: number; y: number } | null) => void;
}

export function useEmailActions({
  currentAccount,
  currentFolder,
  toast,
  refetch,
  selectedEmail,
  setSelectedEmail,
  onEmailSelect,
  setFolderMovePopup,
}: UseEmailActionsArgs) {
  const handleReauthorize = async () => {
    try {
      const { authorization_url } = await accountsApi.getMicrosoftAuthUrl();
      window.location.href = authorization_url;
    } catch (error: any) {
      toast({
        title: 'OAuth Error',
        description: error.message || 'Failed to initiate Microsoft sign-in',
        variant: 'destructive',
      });
    }
  };

  const handleSync = async () => {
    if (!currentAccount) {
      toast({
        title: "No Account Selected",
        description: "Please select an account before syncing.",
        variant: "destructive",
      });
      return;
    }

    try {
      toast({
        title: "Syncing...",
        description: `Starting sync for ${currentAccount.email_address}`,
      });

      const response = await authFetch(`${API_BASE_URL}/dashboard/sync/trigger?account_id=${encodeURIComponent(currentAccount.id)}`, {
        method: 'POST',
      });

      if (response.ok) {
        toast({
          title: "Sync Started",
          description: "Email sync is running in the background. This may take a few moments.",
        });
        // Wait a moment then refetch
        setTimeout(() => refetch(), 2000);
      } else {
        const errorText = await response.text();
        toast({
          title: "Sync Failed",
          description: errorText || "Failed to start email sync",
          variant: "destructive",
        });
      }
    } catch (error) {
      console.error('Failed to trigger sync:', error);
      toast({
        title: "Sync Error",
        description: error instanceof Error ? error.message : "An unknown error occurred",
        variant: "destructive",
      });
    }
  };

  const downloadAttachment = async (messageId: string, filename: string) => {
    if (!currentAccount) return;

    try {
      const url = `${API_BASE_URL}/dashboard/attachments/${encodeURIComponent(messageId)}/${encodeURIComponent(filename)}?account_id=${encodeURIComponent(currentAccount.id)}`;
      await downloadWithAuth(url, filename);
    } catch (error) {
      console.error('Error downloading attachment:', error);
      toast({
        title: "Download Failed",
        description: "Failed to download attachment",
        variant: "destructive",
      });
    }
  };

  const handleDeleteEmail = async (email: Email, event: React.MouseEvent) => {
    // Prevent the click from triggering email selection
    event.stopPropagation();

    if (!currentAccount) return;

    if (!window.confirm(`Are you sure you want to delete "${email.subject || '(No subject)'}"`)) {
      return;
    }

    try {
      const response = await authFetch(`${API_BASE_URL}/dashboard/emails/delete`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          folder: currentFolder,
          uids: [email.uid],
          account_email: currentAccount.email_address
        })
      });

      if (response.ok) {
        toast({
          title: "Email Deleted",
          description: "The email has been deleted successfully.",
        });
        // Refetch emails to update the list
        refetch();
        // Clear selected email if it was deleted
        if (selectedEmail?.uid === email.uid) {
          setSelectedEmail(null);
          onEmailSelect?.(undefined);
        }
      } else {
        const errorData = await response.json();
        toast({
          title: "Delete Failed",
          description: errorData.error || "Failed to delete email",
          variant: "destructive",
        });
      }
    } catch (error) {
      console.error('Error deleting email:', error);
      toast({
        title: "Delete Error",
        description: error instanceof Error ? error.message : "An unknown error occurred",
        variant: "destructive",
      });
    }
  };

  const handleMoveToFolder = async (email: Email, targetFolder: string) => {
    setFolderMovePopup(null); // Close popup immediately

    if (!currentAccount) {
      toast({
        title: "Error",
        description: "No account selected",
        variant: "destructive",
      });
      return;
    }

    if (targetFolder === currentFolder) {
      toast({
        title: "Notice",
        description: "Email is already in this folder",
      });
      return;
    }

    try {
      const response = await authFetch(`${API_BASE_URL}/dashboard/emails/move`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          account_id: currentAccount.id,
          uid: email.uid,
          from_folder: currentFolder,
          to_folder: targetFolder
        })
      });

      const data = await response.json();

      if (response.ok) {
        toast({
          title: "Success",
          description: `Email moved to ${targetFolder}`,
        });
        // Refetch to update the list
        refetch();
      } else {
        const errorData = await response.json().catch(() => ({ error: 'Failed to parse error' }));
        toast({
          title: "Error",
          description: errorData.error || "Failed to move email",
          variant: "destructive",
        });
      }
    } catch (error) {
      console.error('Error moving email:', error);
      toast({
        title: "Error",
        description: error instanceof Error ? error.message : "An unknown error occurred",
        variant: "destructive",
      });
    }
  };

  return {
    handleReauthorize,
    handleSync,
    downloadAttachment,
    handleDeleteEmail,
    handleMoveToFolder,
  };
}
