// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState, useEffect, useRef } from 'react';
import { useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../config/api';
import { Card, CardHeader, CardTitle, CardContent } from '../../components/ui/card';
import { useAccount } from '../../contexts/AccountContext';
import { Button } from '../../components/ui/button';
import { RefreshCw, Mail, PenSquare, Search } from 'lucide-react';
import { useToast } from '../../hooks/use-toast';
import type { AttachmentInfo, ListAttachmentsResponse } from '../../types';
import { SendMailDialog } from './SendMailDialog';
import { ConnectionStatusIndicator } from './ConnectionStatusIndicator';
import { SyncStatusPanel } from './SyncStatusPanel';
import { accountsApi } from '../api/accounts';
import { authFetch, downloadWithAuth } from '../api/authFetch';
import { useNow } from '@/hooks/useNow';
import './EmailBody.css';
import type {
  Email,
  EmailListResponse,
  CachedFolderDetail,
  CachedFoldersResponse,
  EmailListProps,
} from './emailList/types';
import { FolderSelect } from './emailList/FolderSelect';
import { EmailSearchBar } from './emailList/EmailSearchBar';
import { EmailRows } from './emailList/EmailRows';
import { EmailPagination } from './emailList/EmailPagination';
import { EmailPreviewModal } from './emailList/EmailPreviewModal';
import { FolderMovePopup } from './emailList/FolderMovePopup';

export type { EmailContext } from './emailList/types';

const EmailList: React.FC<EmailListProps> = ({
  currentFolder,
  setCurrentFolder,
  onEmailSelect,
  onRefetchReady,
  pendingSelectUid = null,
  pendingSelectFolder,
  pendingSelectAccountId,
  onPendingSelectConsumed,
}) => {
  const now = useNow();
  const { currentAccount } = useAccount();
  const { toast } = useToast();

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

  const [currentPage, setCurrentPage] = useState(1);
  const [selectedEmail, setSelectedEmail] = useState<Email | null>(null);
  // Account+folder combinations already auto-synced (bookkeeping, not display).
  const autoSynced = useRef<Set<string>>(new Set());
  // The selected email's attachments, tagged with the email they belong to:
  // a reply for an email no longer selected is never shown.
  const [attachmentResult, setAttachmentResult] = useState<{
    key: string;
    attachments: AttachmentInfo[];
    messageId: string;
  } | null>(null);
  const [composeDialogOpen, setComposeDialogOpen] = useState(false);
  // The compose dialog is mounted only after the Compose button is first
  // clicked, and only that button opens it (it cannot open itself).
  const [dialogEnabled, setDialogEnabled] = useState(false);

  const [composeMode, setComposeMode] = useState<'compose' | 'reply' | 'forward'>('compose');
  const [composeOriginalEmail, setComposeOriginalEmail] = useState<Email | null>(null);
  const [folderMovePopup, setFolderMovePopup] = useState<{email: Email, x: number, y: number} | null>(null);
  const [searchVisible, setSearchVisible] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const pageSize = 20;

  // Reset to page 1 and clear search when folder or account changes. This
  // adjusts state during render, as React recommends, instead of in an effect.
  const listKey = `${currentAccount?.id}|${currentFolder}`;
  const [listShownFor, setListShownFor] = useState(listKey);
  if (listShownFor !== listKey) {
    setListShownFor(listKey);
    setCurrentPage(1);
    setSelectedEmail(null);
    setSearchQuery('');
    setSearchVisible(false);
  }

  // ...and tell the parent nothing is selected any more.
  useEffect(() => {
    onEmailSelect?.(undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentFolder, currentAccount?.id]);

  // Toggle search visibility - clear search when hiding
  const toggleSearch = () => {
    if (searchVisible) {
      setSearchQuery('');
      setCurrentPage(1);
    }
    setSearchVisible(!searchVisible);
  };

  // Clear search and reset
  const clearSearch = () => {
    setSearchQuery('');
    setCurrentPage(1);
  };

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



  // Expose refetch function to parent
  useEffect(() => {
    if (onRefetchReady) {
      onRefetchReady(() => refetch());
    }
  }, [refetch, onRefetchReady]);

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
        const emailIndex = offset + idx;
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
        // EmailBody resolves by uid; index is best-effort until we locate the page.
        onEmailSelect?.({
          uid: fetched.uid,
          message_id: fetched.message_id ?? null,
          index: 0,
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

  // Validate currentFolder exists when folders data loads or account changes
  useEffect(() => {
    // Only validate if we have folders data and a current folder
    if (foldersData?.folders && foldersData.folders.length > 0 && currentFolder) {
      // If current folder doesn't exist for this account, switch to INBOX
      if (!foldersData.folders.includes(currentFolder)) {
        console.log(`Folder ${currentFolder} doesn't exist for account ${currentAccount?.email_address}, switching to INBOX`);
        setCurrentFolder('INBOX');
      }
    }
    // Only run when account ID or folders data changes, NOT when currentFolder changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentAccount?.id, foldersData]);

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

  const handleMoveClick = (email: Email, event: React.MouseEvent) => {
    event.stopPropagation();
    const rect = (event.target as HTMLElement).getBoundingClientRect();
    setFolderMovePopup({
      email,
      x: rect.left,
      y: rect.bottom + 4
    });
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

  // Close folder popup when clicking outside
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (folderMovePopup) {
        setFolderMovePopup(null);
      }
    };

    document.addEventListener('click', handleClickOutside);
    return () => document.removeEventListener('click', handleClickOutside);
  }, [folderMovePopup]);

  // Close folder popup on ESC
  useEffect(() => {
    const handleEscape = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && folderMovePopup) {
        setFolderMovePopup(null);
      }
    };

    document.addEventListener('keydown', handleEscape);
    return () => document.removeEventListener('keydown', handleEscape);
  }, [folderMovePopup]);

  // Attachments for the selected email. With none selected, none show.
  const attachmentsKey =
    selectedEmail && currentAccount
      ? `${currentAccount.id}|${currentFolder}|${selectedEmail.uid}`
      : null;
  const attachmentsLoaded = attachmentResult !== null && attachmentResult.key === attachmentsKey;
  const attachments = attachmentsLoaded ? attachmentResult.attachments : [];
  const currentMessageId = attachmentsLoaded ? attachmentResult.messageId : '';
  const loadingAttachments = attachmentsKey !== null && !attachmentsLoaded;

  // Fetch them when the selection changes; state changes only in the
  // callbacks, and a reply for an earlier selection is ignored.
  useEffect(() => {
    if (!attachmentsKey || !currentAccount || !selectedEmail) return;
    let ignore = false;
    const show = (found: AttachmentInfo[], messageId: string) => {
      if (!ignore) setAttachmentResult({ key: attachmentsKey, attachments: found, messageId });
    };
    authFetch(
      `${API_BASE_URL}/dashboard/attachments/list?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&uid=${selectedEmail.uid}`
    )
      .then(async (response) => {
        if (!response.ok) {
          console.error('Failed to fetch attachments');
          show([], '');
          return;
        }
        const data: ListAttachmentsResponse = await response.json();
        show(data.attachments, data.message_id);
      })
      .catch((error) => {
        console.error('Error fetching attachments:', error);
        show([], '');
      });
    return () => {
      ignore = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attachmentsKey]);

  // Auto-sync when cache is empty for the current account/folder combination
  useEffect(() => {
    if (!currentAccount) return;

    // Create unique key for this account+folder combination
    const cacheKey = `${currentAccount.id}:${currentFolder}`;

    // Only auto-sync if:
    // 1. We have data loaded
    // 2. The cache is empty (0 emails)
    // 3. Not currently fetching
    // 4. On first page
    // 5. Haven't already auto-synced for this account+folder combination
    if (data && data.emails.length === 0 && !isFetching && currentPage === 1 && !autoSynced.current.has(cacheKey)) {
      console.log(`Cache is empty for account ${currentAccount.email_address} folder ${currentFolder}, triggering automatic sync...`);

      // Mark this account+folder as auto-synced
      autoSynced.current.add(cacheKey);

      // Trigger the sync
      handleSync();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data, isFetching, currentPage, currentAccount?.id, currentFolder]);

  // Filter emails based on search query (client-side filtering)
  const loadedEmails = data?.emails;
  const filteredEmails = React.useMemo(() => {
    if (!loadedEmails || !searchQuery.trim()) {
      return loadedEmails || [];
    }
    const query = searchQuery.toLowerCase();
    return loadedEmails.filter(email => {
      const subject = (email.subject || '').toLowerCase();
      const from = (email.from_name || email.from_address || '').toLowerCase();
      const to = (email.to_addresses || []).join(' ').toLowerCase();
      const body = (email.body_text || '').toLowerCase();
      return subject.includes(query) || from.includes(query) || to.includes(query) || body.includes(query);
    });
  }, [loadedEmails, searchQuery]);

  // When searching, pagination is based on filtered results
  const displayedCount = searchQuery.trim() ? filteredEmails.length : (data?.count || 0);
  const totalPages = Math.ceil(displayedCount / pageSize);

  const getFolderDetail = (folderName: string): CachedFolderDetail | undefined => {
    return foldersData?.folder_details?.find(d => d.name === folderName);
  };

  const formatSyncTime = (timestamp: string | null): string | null => {
    if (!timestamp) return null;
    const diffMs = now - new Date(timestamp).getTime();
    const diffMins = Math.floor(diffMs / 60000);
    if (diffMins < 1) return 'just now';
    if (diffMins < 60) return `${diffMins}m ago`;
    const diffHours = Math.floor(diffMins / 60);
    if (diffHours < 24) return `${diffHours}h ago`;
    return `${Math.floor(diffHours / 24)}d ago`;
  };

  // Handle ESC key to close modal
  useEffect(() => {
    const handleEsc = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setSelectedEmail(null);
        onEmailSelect?.(undefined);
      }
    };

    if (selectedEmail) {
      document.addEventListener('keydown', handleEsc);
      return () => document.removeEventListener('keydown', handleEsc);
    }
  }, [selectedEmail]);

  if (!currentAccount) {
    return (
      <Card className="h-full flex flex-col min-h-0">
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            <Mail className="h-5 w-5" />
            Email List
          </CardTitle>
        </CardHeader>
        <CardContent className="flex-1 flex items-center justify-center">
          <p className="text-muted-foreground">No account selected. Please select an account to view emails.</p>
        </CardContent>
      </Card>
    );
  }

  if (error) {
    return (
      <Card className="h-full flex flex-col min-h-0">
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            <Mail className="h-5 w-5" />
            Email List
          </CardTitle>
        </CardHeader>
        <CardContent className="p-6">
          <p className="text-red-500">Error loading emails: {(error as Error).message}</p>
          <Button onClick={() => refetch()} className="mt-4">
            <RefreshCw className="mr-2 h-4 w-4" />
            Retry
          </Button>
        </CardContent>
      </Card>
    );
  }

  return (
    <>
    <Card className="h-full flex flex-col min-h-0">
      <CardHeader className="flex flex-row items-center justify-between flex-shrink-0">
        <CardTitle className="flex items-center gap-3">
          <Mail className="h-5 w-5" />
          <FolderSelect currentAccount={currentAccount} currentFolder={currentFolder} setCurrentFolder={setCurrentFolder} foldersLoading={foldersLoading} foldersData={foldersData} getFolderDetail={getFolderDetail} formatSyncTime={formatSyncTime} />
          {currentAccount?.connection_status?.imap && (
            <ConnectionStatusIndicator
              label="IMAP"
              attempt={currentAccount.connection_status.imap}
              compact
              onReauthorize={currentAccount.oauth_provider === 'microsoft' ? handleReauthorize : undefined}
            />
          )}
          <span className="text-sm font-normal text-muted-foreground">
            ({data?.emails.length || 0} of {data?.count || 0} emails)
          </span>
        </CardTitle>
        <div className="flex gap-2">
          <Button
            onClick={toggleSearch}
            size="sm"
            variant={searchVisible ? "secondary" : "outline"}
            title={searchVisible ? "Hide search" : "Search emails"}
          >
            <Search className="h-4 w-4" />
          </Button>
          <Button
            onClick={() => {
              setDialogEnabled(true);
              setComposeDialogOpen(true);
            }}
            size="sm"
            variant="default"
          >
            <PenSquare className="mr-2 h-4 w-4" />
            Compose
          </Button>
          <SyncStatusPanel
            accountId={currentAccount?.id}
            folder={currentFolder}
            folderLastSync={getFolderDetail(currentFolder)?.last_sync}
            onSyncComplete={() => { refetch(); refetchFolders(); }}
          />
        </div>
      </CardHeader>

      {/* Search Input */}
      {searchVisible && (
        <EmailSearchBar searchQuery={searchQuery} setSearchQuery={setSearchQuery} setCurrentPage={setCurrentPage} clearSearch={clearSearch} filteredEmails={filteredEmails} />
      )}
      <CardContent className="flex-1 flex flex-col overflow-hidden">
        {isLoading ? (
          <div className="flex items-center justify-center p-8">
            <RefreshCw className="h-8 w-8 animate-spin text-gray-400" />
          </div>
        ) : (
          <>
            <EmailRows filteredEmails={filteredEmails} currentPage={currentPage} pageSize={pageSize} onEmailSelect={onEmailSelect} setSelectedEmail={setSelectedEmail} currentFolder={currentFolder} handleMoveClick={handleMoveClick} handleDeleteEmail={handleDeleteEmail} />

            {/* Pagination */}
            <EmailPagination currentPage={currentPage} setCurrentPage={setCurrentPage} totalPages={totalPages} />
          </>
        )}

        {/* Email Preview Modal — theme tokens (not hardcoded white) so dark mode text stays readable */}
        {selectedEmail && (
          <EmailPreviewModal selectedEmail={selectedEmail} setSelectedEmail={setSelectedEmail} onEmailSelect={onEmailSelect} currentAccount={currentAccount} loadingAttachments={loadingAttachments} attachments={attachments} currentMessageId={currentMessageId} downloadAttachment={downloadAttachment} />
        )}
      </CardContent>

      {/* Send Mail Dialog - Only render when explicitly enabled by user interaction */}
      {dialogEnabled && (
        <SendMailDialog
          open={composeDialogOpen}
          onOpenChange={(open) => {
            console.log('[EmailList] onOpenChange called with:', open, 'current state:', composeDialogOpen, 'dialogEnabled:', dialogEnabled);
            if (open) {
              // Prevent the dialog from opening itself directly
              return;
            }
            setComposeDialogOpen(false);

            if (!open) {
              // Reset to compose mode when dialog closes
              setComposeMode('compose');
              setComposeOriginalEmail(null);
            }
          }}
          accountEmail={currentAccount?.email_address}
          mode={composeMode}
          originalEmail={composeOriginalEmail || undefined}
          onSuccess={() => {
          // Immediate refetch (email is queued but not in IMAP yet)
          refetch();
          // Delayed refetches to catch the email appearing in Outbox then moving to Sent
          setTimeout(() => refetch(), 2000);  // After worker saves to Outbox
          setTimeout(() => refetch(), 8000);  // After worker moves to Sent
        }}
      />
      )}
    </Card>

    {/* Folder Move Popup */}
    {folderMovePopup && foldersData && (
      <FolderMovePopup folderMovePopup={folderMovePopup} foldersData={foldersData} currentFolder={currentFolder} handleMoveToFolder={handleMoveToFolder} />
    )}
    </>
  );
};

export default EmailList;