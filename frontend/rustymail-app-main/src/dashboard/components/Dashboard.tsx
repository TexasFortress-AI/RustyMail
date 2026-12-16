// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.


import React, { useState, useRef, useEffect } from 'react';
import { useSearchParams } from 'react-router';
import { useSSEEvents } from '@/dashboard/hooks/useSSEEvents';
import { useToast } from '@/components/ui/use-toast';
import { GripHorizontal, GripVertical } from 'lucide-react';
import TopBar from './TopBar';
import StatsPanel from './StatsPanel';
import ClientListPanel from './ClientListPanel';
import type { EmailContext } from './EmailList';
import { AccountListPanel } from './AccountListPanel';
import { googleSetup, type GoogleDraft } from './accountForm/googleSetup';
import { AccountFormDialog } from './AccountFormDialog';
import ModelsPanel from './ModelsPanel';
import SamplerConfigPanel from './SamplerConfigPanel';
import JobsPanel from './JobsPanel';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Account } from '@/types';
import { useAccount } from '@/contexts/AccountContext';
import { useDashboardResizers } from './dashboard/useDashboardResizers';
import { useDeepLinkParams } from './dashboard/useDeepLinkParams';
import MailPanes from './dashboard/MailPanes';
import AssistantPanes from './dashboard/AssistantPanes';
import DashboardTabList from './dashboard/DashboardTabList';
import Rail from './dashboard/Rail';
import FolderTreePane from './folderTree/FolderTreePane';
import SearchScreen from './search/SearchScreen';
import WorkbenchScreens from './dashboard/WorkbenchScreens';
import TopSearchBox from './search/TopSearchBox';
import {
  ASSISTANT_TAB,
  DEVELOPER_TABS,
  ACCOUNTS_TAB,
  EMAIL_TAB,
  PROCESS_TAB,
  SEARCH_TAB,
  dashboardLayout,
  dashboardTabs,
  emailTabHoldsAssistant,
  initialEmailListWidth,
  isDeveloperTab,
  keepsMailTabsMounted,
  startTab,
  usesRail,
} from './dashboard/dashboardLayout';

// Chosen when the dashboard is built; unset keeps the four-pane Email tab.
const layout = dashboardLayout(import.meta.env.VITE_DASHBOARD_LAYOUT);
const assistantOnEmailTab = emailTabHoldsAssistant(layout);
const railShown = usesRail(layout);
// Radix unmounts a hidden tab unless told otherwise; it takes true or nothing.
const keepMounted = keepsMailTabsMounted(layout) || undefined;
const FULL_HEIGHT_PERCENT = 100;

const Dashboard: React.FC = () => {
  // Initialize SSE event listener
  useSSEEvents();

  // Toast and URL params for OAuth redirect handling
  const { toast } = useToast();
  const [searchParams, setSearchParams] = useSearchParams();

  // Get account context
  const { refreshAccounts, currentAccount, loading: accountsLoading, accounts, switchAccount } = useAccount();

  // Active tab state
  // Returning from OAuth sign-in (?oauth=...) opens the Accounts tab, and so does
  // ?tab=accounts, which a fresh install with no account yet is sent to.
  const [activeTab, setActiveTab] = useState(() =>
    searchParams.get('oauth') || searchParams.get('tab') === ACCOUNTS_TAB ? ACCOUNTS_TAB : startTab(layout)
  );

  // Deep-link: select a specific email by UID after account/folder are applied
  const [pendingDeepLink, setPendingDeepLink] = useState<{
    uid: number;
    folder?: string;
    accountId?: string;
  } | null>(null);
  const deepLinkConsumedRef = useRef(false);
  const skipNextFolderResetRef = useRef(false);

  // Handle OAuth redirect query params (?oauth=success&email=... or ?oauth=error&message=...)
  // Only strip oauth-related params so deep-link params are not wiped if present.
  useEffect(() => {
    const oauthStatus = searchParams.get('oauth');
    if (!oauthStatus) return;

    if (oauthStatus === 'success') {
      const email = searchParams.get('email') || 'unknown';
      toast({
        title: 'OAuth Successful',
        description: `Account ${email} linked successfully.`,
      });
      refreshAccounts();
    } else if (oauthStatus === 'error') {
      const message = searchParams.get('message') || 'Unknown error';
      toast({
        title: 'OAuth Failed',
        description: message,
        variant: 'destructive',
      });
    }

    const next = new URLSearchParams(searchParams);
    next.delete('oauth');
    next.delete('email');
    next.delete('message');
    setSearchParams(next, { replace: true });
  }, [searchParams, setSearchParams, toast, refreshAccounts]);

  // Current folder state (shared between EmailList and ChatbotPanel)
  // Initialize from localStorage or default to 'INBOX'
  const [currentFolder, setCurrentFolder] = useState(() => {
    if (railShown) return 'INBOX';
    const saved = localStorage.getItem('rustymail_current_folder');
    return saved || 'INBOX';
  });

  // Save current folder to localStorage when it changes
  useEffect(() => {
    localStorage.setItem('rustymail_current_folder', currentFolder);
  }, [currentFolder]);

  // Reset folder to INBOX when switching accounts (skip initial load to preserve localStorage).
  // Deep links that switch account + folder set skipNextFolderResetRef to avoid clobbering.
  const isInitialAccountLoad = useRef(true);
  useEffect(() => {
    if (isInitialAccountLoad.current) {
      isInitialAccountLoad.current = false;
      return;
    }
    if (skipNextFolderResetRef.current) {
      skipNextFolderResetRef.current = false;
      return;
    }
    setCurrentFolder('INBOX');
  }, [currentAccount?.id]);

  useDeepLinkParams({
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
  });

  // What is typed in the top bar's search box, and the results it searches into.
  const [searchText, setSearchText] = useState('');
  const searchResultsRef = useRef<HTMLUListElement>(null);

  // Selected email context (for MCP tools)
  const [selectedEmailContext, setSelectedEmailContext] = useState<EmailContext | undefined>(undefined);


  // A one-time native setup restarts the service. Reopen only the matching form.
  const [googleDraft, setGoogleDraft] = useState<GoogleDraft | null>(null);
  useEffect(() => {
    void googleSetup()?.postMessage({action: 'resume'}).then(draft => {
      if (draft.email && typeof draft.name === 'string' && typeof draft.isDefault === 'boolean'
          && typeof draft.editing === 'boolean') {
        setActiveTab(ACCOUNTS_TAB);
        setGoogleDraft({email: draft.email, name: draft.name, isDefault: draft.isDefault, editing: draft.editing});
      }
    }).catch(() => {});
  }, []);

  // Account management state
  const [accountFormOpen, setAccountFormOpen] = useState(false);
  const [selectedAccount, setSelectedAccount] = useState<Account | null>(null);
  const resumedAccount = googleDraft && accounts.find(
    a => a.email_address.toLowerCase() === googleDraft.email.toLowerCase()
  );

  const {
    emailTopHeight,
    isResizingEmail,
    emailListWidth,
    isResizingEmailTop,
    isResizingSystem,
    emailBottomChatbotWidth,
    isResizingEmailBottom,
    handleEmailResizeStart,
    handleEmailTopResizeStart,
    handleSystemResizeStart,
    handleEmailBottomResizeStart,
  } = useDashboardResizers(initialEmailListWidth(layout));

  // The assistant and the MCP tools, wherever the layout puts them.
  const assistantPanes = (heightPercent: number) => (
    <AssistantPanes
      heightPercent={heightPercent}
      chatbotWidthPercent={emailBottomChatbotWidth}
      isResizing={isResizingEmailBottom}
      onResizeStart={handleEmailBottomResizeStart}
      currentFolder={currentFolder}
      selectedEmailContext={selectedEmailContext}
      accountsLoading={accountsLoading}
      currentAccount={currentAccount}
    />
  );

  return (
    <div
      className="h-screen bg-gradient-to-br from-background to-secondary/30 flex flex-col"
      data-testid="dashboard-layout"
    >
      <TopBar
        onAddAccount={() => {
          setSelectedAccount(null);
          setAccountFormOpen(true);
        }}
        searchBox={
          railShown && (
            <TopSearchBox
              text={searchText}
              onTextChange={setSearchText}
              onSearchWanted={() => setActiveTab(SEARCH_TAB)}
              resultsRef={searchResultsRef}
            />
          )
        }
      />

      <div className="flex flex-1 min-h-0">
      {railShown && <Rail activeTab={activeTab} onTabChosen={setActiveTab} />}
      <div
        className={'flex-1 flex flex-col h-full min-h-0 min-w-0 ' +
          (railShown && (activeTab === EMAIL_TAB || activeTab === PROCESS_TAB) ? '' : 'container mx-auto px-4 py-6')}
        data-testid="dashboard-container"
      >
        <Tabs value={activeTab} onValueChange={setActiveTab} className="flex-1 flex flex-col min-h-0">
          {!railShown && <DashboardTabList tabs={dashboardTabs(layout)} />}
          {railShown && isDeveloperTab(activeTab) && <DashboardTabList tabs={DEVELOPER_TABS} />}

          {/* Working through the inbox, the two lists it fills, and the apps connected */}
          {railShown && <WorkbenchScreens activeTab={activeTab} onTabChosen={setActiveTab} />}

          {/* Search screen, in the layouts with a search box in the top bar */}
          {railShown && (
            <TabsContent value={SEARCH_TAB} forceMount className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden" data-testid="search-tab-container">
              <SearchScreen text={searchText} resultsRef={searchResultsRef} />
            </TabsContent>
          )}

          {/* Email Tab */}
          <TabsContent value={EMAIL_TAB} forceMount={keepMounted} className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden" data-testid="email-tab-container">
            <MailPanes
              heightPercent={assistantOnEmailTab ? emailTopHeight : FULL_HEIGHT_PERCENT}
              listWidthPercent={emailListWidth}
              isResizing={isResizingEmailTop}
              onResizeStart={handleEmailTopResizeStart}
              currentFolder={currentFolder}
              setCurrentFolder={setCurrentFolder}
              selectedEmailContext={selectedEmailContext}
              onEmailSelect={setSelectedEmailContext}
              pendingDeepLink={pendingDeepLink}
              onPendingDeepLinkConsumed={() => setPendingDeepLink(null)}
              folderTree={
                railShown && <FolderTreePane currentFolder={currentFolder} setCurrentFolder={setCurrentFolder} />
              }
            />

            {assistantOnEmailTab && (
              <>
                {/* Horizontal Splitter between top and bottom */}
                <div
                  className={`
                    relative h-4 py-1 bg-muted/30 cursor-ns-resize flex items-center justify-center
                    hover:bg-muted/50 transition-colors duration-150 select-none flex-shrink-0
                    ${isResizingEmail ? 'bg-primary/20' : ''}
                  `}
                  onMouseDown={handleEmailResizeStart}
                  title="Drag to resize panels"
                >
                  <GripHorizontal className="h-3 w-3 text-muted-foreground pointer-events-none w-full justify-center" />
                </div>

                {assistantPanes(FULL_HEIGHT_PERCENT - emailTopHeight)}
              </>
            )}
          </TabsContent>

          {/* Assistant Tab, when the layout gives the assistant a tab of its own */}
          {!assistantOnEmailTab && (
            <TabsContent value={ASSISTANT_TAB} forceMount={keepMounted} className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden" data-testid="assistant-tab-container">
              {assistantPanes(FULL_HEIGHT_PERCENT)}
            </TabsContent>
          )}

          {/* Accounts Tab */}
          <TabsContent value="accounts" className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden">
            <div className="flex-1 overflow-auto">
              <AccountListPanel
                onAddAccount={() => {
                  setSelectedAccount(null);
                  setAccountFormOpen(true);
                }}
                onEditAccount={(account) => {
                  setSelectedAccount(account);
                  setAccountFormOpen(true);
                }}
              />
            </div>
          </TabsContent>

          {/* Jobs Tab */}
          <TabsContent value="jobs" className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden">
            <JobsPanel onNavigateToModels={() => setActiveTab('models')} />
          </TabsContent>

          {/* Models Tab */}
          <TabsContent value="models" className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden">
            <Tabs defaultValue="models-config" className="flex-1 flex flex-col min-h-0">
              <TabsList className="grid w-full max-w-md grid-cols-2 mb-4">
                <TabsTrigger value="models-config">Model Selection</TabsTrigger>
                <TabsTrigger value="sampler-config">Sampler Settings</TabsTrigger>
              </TabsList>
              <TabsContent value="models-config" className="flex-1 min-h-0 overflow-auto mt-0">
                <ModelsPanel />
              </TabsContent>
              <TabsContent value="sampler-config" className="flex-1 min-h-0 overflow-auto mt-0">
                <SamplerConfigPanel />
              </TabsContent>
            </Tabs>
          </TabsContent>

          {/* System Tab */}
          <TabsContent value="system" className="flex-1 flex gap-6 min-h-0 mt-0 data-[state=inactive]:hidden" data-testid="system-tab-container">
            {/* Left panel - StatsPanel */}
            <div className="flex-1 overflow-hidden min-h-0">
              <StatsPanel />
            </div>

            {/* Vertical Splitter */}
            <div
              className={`
                relative w-4 px-1 bg-muted/30 cursor-ew-resize flex items-center justify-center
                hover:bg-muted/50 transition-colors duration-150 select-none flex-shrink-0
                ${isResizingSystem ? 'bg-primary/20' : ''}
              `}
              onMouseDown={handleSystemResizeStart}
              title="Drag to resize panels"
            >
              <GripVertical className="h-4 w-4 text-muted-foreground pointer-events-none" />
            </div>

            {/* Right panel - ClientListPanel */}
            <div className="flex-1 overflow-hidden min-h-0">
              <ClientListPanel />
            </div>
          </TabsContent>
        </Tabs>
      </div>
      </div>

      {/* Account Form Dialog */}
      <AccountFormDialog
        open={accountFormOpen || (!!googleDraft && !accountsLoading)}
        googleDraft={googleDraft}
        onOpenChange={open => {
          if (!open) setGoogleDraft(null);
          setAccountFormOpen(open);
        }}
        account={resumedAccount || selectedAccount}
        onSuccess={() => {
          refreshAccounts();
          setGoogleDraft(null);
          setAccountFormOpen(false);
          setSelectedAccount(null);
        }}
      />
    </div>
  );
};

export default Dashboard;
