// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState, useEffect, useRef } from 'react';
import { Card, CardHeader, CardTitle, CardContent } from '../../components/ui/card';
import { useAccount } from '../../contexts/AccountContext';
import { Button } from '../../components/ui/button';
import { RefreshCw, Mail, PenSquare, Search } from 'lucide-react';
import { useToast } from '../../hooks/use-toast';
import { SendMailDialog } from './SendMailDialog';
import { ConnectionStatusIndicator } from './ConnectionStatusIndicator';
import { SyncStatusPanel } from './SyncStatusPanel';
import { useNow } from '@/hooks/useNow';
import './EmailBody.css';
import type {
  Email,
  CachedFolderDetail,
  EmailListProps,
} from './emailList/types';
import { FolderSelect } from './emailList/FolderSelect';
import { EmailSearchBar } from './emailList/EmailSearchBar';
import { InboxSwitch } from './emailList/InboxViews';
import { readRules, readView, rulesKey, updateRule, viewKey, type Group, type InboxView, type Pages } from './emailList/inbox';
import { EmailRows } from './emailList/EmailRows';
import { EmailPagination } from './emailList/EmailPagination';
import { EmailPreviewModal } from './emailList/EmailPreviewModal';
import { FolderMovePopup } from './emailList/FolderMovePopup';
import { useEmailListQueries } from './emailList/useEmailListQueries';
import { useDeepLinkSelect } from './emailList/useDeepLinkSelect';
import { useFolderMovePopup } from './emailList/useFolderMovePopup';
import { useEmailActions } from './emailList/useEmailActions';
import { useSelectedEmailAttachments } from './emailList/useSelectedEmailAttachments';

export type { EmailContext } from './emailList/types';

// What the toolbar shows depends on its own width, not the window's: the list shares
// the window with the reading pane, so the window's width says nothing about its room.
// The widths are of the toolbar inside its padding, which is what a container query measures.
//
// From 30.5rem (488px) the count and the Compose label fit on the line beside the idle
// sync button with the folder picker at its narrowest. The mail-first list starts just
// wider than that in a 1280-wide window (MAIL_FIRST_EMAIL_LIST_WIDTH in dashboardLayout.ts).
const TOOLBAR_ROOMY_ONLY = 'hidden [@container(min-width:30.5rem)]:inline';
// A running sync swaps the sync button for a wider progress bar (marked data-syncing by
// SyncStatusPanel). Below 33rem (528px) the count gives its place to it.
const TOOLBAR_COUNT_YIELDS_TO_SYNC = '[@container(max-width:32.99rem)]:group-has-[[data-syncing]]/toolbar:hidden';

const EmailList: React.FC<EmailListProps> = ({
  currentFolder,
  setCurrentFolder,
  onEmailSelect,
  selectedUid,
  onRefetchReady,
  pendingSelectUid = null,
  pendingSelectFolder,
  pendingSelectAccountId,
  onPendingSelectConsumed,
}) => {
  const now = useNow();
  const { currentAccount } = useAccount();
  const { toast } = useToast();

  const [currentPage, setCurrentPage] = useState(1);
  const [selectedEmail, setSelectedEmail] = useState<Email | null>(null);
  // Account+folder combinations already auto-synced (bookkeeping, not display).
  const autoSynced = useRef<Set<string>>(new Set());
  const [composeDialogOpen, setComposeDialogOpen] = useState(false);
  // The compose dialog is mounted only after the Compose button is first
  // clicked, and only that button opens it (it cannot open itself).
  const [dialogEnabled, setDialogEnabled] = useState(false);

  const [composeMode, setComposeMode] = useState<'compose' | 'reply' | 'forward'>('compose');
  const [composeOriginalEmail, setComposeOriginalEmail] = useState<Email | null>(null);
  const [searchVisible, setSearchVisible] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const pageSize = 20;
  const [view, setView] = useState(() => readView(localStorage.getItem(viewKey)));
  const [pages, setPages] = useState<Pages>({});
  const [rules, setRules] = useState(() => readRules(localStorage.getItem(rulesKey)));
  const inbox = currentFolder.toUpperCase() === 'INBOX';
  const focused = inbox && view === 'focus';
  const [filter, setFilter] = useState('');
  useEffect(() => {
    if (!focused || !searchQuery.trim()) return;
    const timer = setTimeout(() => setFilter(searchQuery.trim()), 250);
    return () => clearTimeout(timer);
  }, [focused, searchQuery]);

  function chooseView(next: InboxView) {
    if (view === next) return;
    // Switching views is a local layout choice, never a request to sync.
    if (currentAccount) autoSynced.current.add(currentAccount.id + ':' + currentFolder);
    setView(next);
    setCurrentPage(1);
    setPages({});
    setFilter('');
    setSearchQuery('');
    setSearchVisible(false);
    localStorage.setItem(viewKey, next);
  }

  function setRule(key: string, group?: Group) {
    const updated = updateRule(rules, key, group);
    setRules(updated);
    setPages({});
    localStorage.setItem(rulesKey, JSON.stringify(updated));
    toast({ title: group ? 'Sender grouped in ' + group[0].toUpperCase() + group.slice(1) : 'Automatic grouping restored',
      description: 'Only the Focus view changed. Your messages stayed in the inbox.' });
  }

  // Reset to page 1 and clear search when folder or account changes. This
  // adjusts state during render, as React recommends, instead of in an effect.
  const listKey = `${currentAccount?.id}|${currentFolder}`;
  const [listShownFor, setListShownFor] = useState(listKey);
  if (listShownFor !== listKey) {
    setListShownFor(listKey);
    setFilter('');
    setPages({});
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

  const { data, isLoading, error, refetch, isFetching, foldersData, foldersLoading, foldersError, refetchFolders } = useEmailListQueries({
    currentAccount, currentFolder, currentPage, pageSize,
    focus: focused ? { pages, rules, filter: searchQuery.trim() ? filter : '' } : undefined,
  });

  // Expose refetch function to parent
  useEffect(() => {
    if (onRefetchReady) {
      onRefetchReady(() => refetch());
    }
  }, [refetch, onRefetchReady]);

  useDeepLinkSelect({ pendingSelectUid, pendingSelectFolder, pendingSelectAccountId, onPendingSelectConsumed, onEmailSelect, currentAccount, currentFolder, currentPage, pageSize, data, setSelectedEmail, setCurrentPage, toast });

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

  const { folderMovePopup, setFolderMovePopup, handleMoveClick } = useFolderMovePopup();
  const { handleReauthorize, handleSync, downloadAttachment, handleDeleteEmail, handleMoveToFolder } = useEmailActions({ currentAccount, currentFolder, toast, refetch, selectedEmail, setSelectedEmail, onEmailSelect, setFolderMovePopup });

  const { attachments, currentMessageId, loadingAttachments } = useSelectedEmailAttachments({ selectedEmail, currentAccount, currentFolder });

  // Auto-sync when cache is empty for the current account/folder combination
  useEffect(() => {
    if (!currentAccount || focused || data?.sections) return;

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
  }, [data, isFetching, currentPage, currentAccount?.id, currentFolder, focused]);

  // Filter emails based on search query (client-side filtering)
  const loadedEmails = data?.emails;
  const filteredEmails = React.useMemo(() => {
    if (focused || !loadedEmails || !searchQuery.trim()) {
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
  }, [loadedEmails, searchQuery, focused]);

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

  // Handle ESC key to close modal. The mail stays selected in the reading pane.
  useEffect(() => {
    const handleEsc = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setSelectedEmail(null);
      }
    };

    if (selectedEmail) {
      document.addEventListener('keydown', handleEsc);
      return () => document.removeEventListener('keydown', handleEsc);
    }
  }, [selectedEmail]);

  if (!currentAccount) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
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

  if (error && !focused) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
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
    <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
      {/* The toolbar stays on one line at any list width: the folder picker shrinks, the
          count and the Compose label only show when the toolbar itself (not the window)
          is wide enough for them, and the count makes way for the sync progress bar. */}
      <CardHeader className="group/toolbar flex flex-row flex-wrap items-center gap-2 space-y-0 px-3 py-2 border-b flex-shrink-0 [container-type:inline-size]">
        <FolderSelect currentAccount={currentAccount} currentFolder={currentFolder} setCurrentFolder={setCurrentFolder} foldersLoading={foldersLoading} foldersData={foldersData} getFolderDetail={getFolderDetail} formatSyncTime={formatSyncTime} />
        {currentAccount?.connection_status?.imap && (
          <ConnectionStatusIndicator
            label="IMAP"
            attempt={currentAccount.connection_status.imap}
            compact
            onReauthorize={currentAccount.oauth_provider === 'microsoft' ? handleReauthorize : undefined}
          />
        )}
        <span className={`${TOOLBAR_ROOMY_ONLY} ${TOOLBAR_COUNT_YIELDS_TO_SYNC} whitespace-nowrap text-xs text-muted-foreground`}>
          {focused ? (data?.count ?? 0).toLocaleString() + ' total' :
            (data?.emails.length || 0).toLocaleString() + ' of ' + (data?.count || 0).toLocaleString()}
        </span>
        <div className="flex items-center gap-2 ml-auto flex-shrink-0">
          <Button
            onClick={toggleSearch}
            size="sm"
            variant={searchVisible ? "secondary" : "outline"}
            className="h-8 w-8 p-0"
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
            className="h-8 px-2"
            title="Compose"
            aria-label="Compose"
          >
            <PenSquare className="h-4 w-4" />
            <span className={TOOLBAR_ROOMY_ONLY}>Compose</span>
          </Button>
          <SyncStatusPanel
            accountId={currentAccount?.id}
            folder={currentFolder}
            folderLastSync={getFolderDetail(currentFolder)?.last_sync}
            onSyncComplete={() => { refetch(); refetchFolders(); }}
          />
        </div>
      </CardHeader>

      {inbox && <InboxSwitch view={view} choose={chooseView} />}
      {/* Search Input */}
      {searchVisible && (
        <EmailSearchBar searchQuery={searchQuery} focusCount={focused ? data?.count ?? 0 : undefined}
          setSearchQuery={value => { setSearchQuery(value); setPages({}); if (!value) setFilter(''); }} setCurrentPage={setCurrentPage} clearSearch={clearSearch} filteredEmails={filteredEmails} />
      )}
      <CardContent className="flex-1 flex flex-col overflow-hidden p-0">
        {error ? (
          <div className="p-4 text-sm">
            <p>Focus couldn’t group this inbox. You can still use Classic.</p>
            <Button variant="outline" size="sm" className="mt-3" onClick={() => refetch()}>Try again</Button>
          </div>
        ) : isLoading ? (
          <div className="flex items-center justify-center p-8">
            <RefreshCw className="h-8 w-8 animate-spin text-muted-foreground" />
          </div>
        ) : (
          <>
            {filteredEmails.length === 0 && (
              <p className="p-6 text-center text-sm text-muted-foreground">
                {searchQuery ? 'No matching mail.' : 'No mail downloaded in this folder yet.'}
              </p>
            )}
            <EmailRows key={listKey + view + currentPage}
              focus={data?.sections ? { sections: data.sections, rules, filtering: !!searchQuery.trim(), setRule,
                go: (group, page) => setPages(previous => ({ ...previous, [group]: page })) } : undefined}
              filteredEmails={filteredEmails} currentPage={currentPage} pageSize={pageSize} selectedUid={selectedUid} onEmailSelect={onEmailSelect} setSelectedEmail={setSelectedEmail} currentFolder={currentFolder} handleMoveClick={handleMoveClick} handleDeleteEmail={handleDeleteEmail} />

            {/* Pagination */}
            {!focused && totalPages > 1 && <EmailPagination currentPage={currentPage} setCurrentPage={setCurrentPage} totalPages={totalPages} />}
          </>
        )}

        {/* Email Preview Modal — theme tokens (not hardcoded white) so dark mode text stays readable */}
        {selectedEmail && (
          <EmailPreviewModal selectedEmail={selectedEmail} setSelectedEmail={setSelectedEmail} currentAccount={currentAccount} loadingAttachments={loadingAttachments} attachments={attachments} currentMessageId={currentMessageId} downloadAttachment={downloadAttachment} />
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