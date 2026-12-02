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
import ChatbotPanel from './ChatbotPanel';
import McpTools from './McpTools';
import EmailBody from './EmailBody';
import EmailList, { EmailContext } from './EmailList';
import { AccountListPanel } from './AccountListPanel';
import { AccountFormDialog } from './AccountFormDialog';
import ModelsPanel from './ModelsPanel';
import SamplerConfigPanel from './SamplerConfigPanel';
import JobsPanel from './JobsPanel';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Account } from '@/types';
import { useAccount } from '@/contexts/AccountContext';

const Dashboard: React.FC = () => {
  // Initialize SSE event listener
  useSSEEvents();

  // Toast and URL params for OAuth redirect handling
  const { toast } = useToast();
  const [searchParams, setSearchParams] = useSearchParams();

  // Get account context
  const { refreshAccounts, currentAccount, loading: accountsLoading, accounts, switchAccount } = useAccount();

  // Active tab state
  // Returning from OAuth sign-in (?oauth=...) opens the Accounts tab.
  const [activeTab, setActiveTab] = useState(() =>
    searchParams.get('oauth') ? 'accounts' : 'email'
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
  ]);

  // Selected email context (for MCP tools)
  const [selectedEmailContext, setSelectedEmailContext] = useState<EmailContext | undefined>(undefined);


  // Account management state
  const [accountFormOpen, setAccountFormOpen] = useState(false);
  const [selectedAccount, setSelectedAccount] = useState<Account | null>(null);

  // Splitter state for Email tab (vertical - top/bottom)
  const [emailTopHeight, setEmailTopHeight] = useState(60); // percentage for top section
  const [isResizingEmail, setIsResizingEmail] = useState(false);
  const emailResizeStartRef = useRef({ clientY: 0, startTopHeight: 0, containerHeight: 0 });

  // Splitter state for Email top section (horizontal - EmailList/McpTools)
  const [emailListWidth, setEmailListWidth] = useState(50); // percentage for EmailList
  const [isResizingEmailTop, setIsResizingEmailTop] = useState(false);
  const emailTopResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Splitter state for System tab
  const [systemLeftWidth, setSystemLeftWidth] = useState(50); // percentage for left panel
  const [isResizingSystem, setIsResizingSystem] = useState(false);
  const systemResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Splitter state for Email bottom section (horizontal - Chatbot/McpTools)
  const [emailBottomChatbotWidth, setEmailBottomChatbotWidth] = useState(50); // percentage for Chatbot
  const [isResizingEmailBottom, setIsResizingEmailBottom] = useState(false);
  const emailBottomResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Handle Email tab vertical splitter resize
  const handleEmailResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = document.querySelector('[data-testid="email-tab-container"]') as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmail(true);
    emailResizeStartRef.current = {
      clientY: e.clientY,
      startTopHeight: emailTopHeight,
      containerHeight: containerRect.height
    };
  };

  useEffect(() => {
    const handleEmailMouseMove = (e: MouseEvent) => {
      if (!isResizingEmail) return;

      const container = document.querySelector('[data-testid="email-tab-container"]') as HTMLElement;
      if (!container) return;

      const containerRect = container.getBoundingClientRect();
      const deltaY = e.clientY - emailResizeStartRef.current.clientY;
      const deltaPercentage = (deltaY / containerRect.height) * 100;
      const newTopHeight = Math.max(20, Math.min(80, emailResizeStartRef.current.startTopHeight + deltaPercentage));
      setEmailTopHeight(newTopHeight);
    };

    const handleEmailMouseUp = () => {
      setIsResizingEmail(false);
    };

    if (isResizingEmail) {
      document.addEventListener('mousemove', handleEmailMouseMove);
      document.addEventListener('mouseup', handleEmailMouseUp);
      document.body.style.cursor = 'ns-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailMouseMove);
      document.removeEventListener('mouseup', handleEmailMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmail, emailTopHeight]);

  // Handle Email top section horizontal splitter resize
  const handleEmailTopResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = e.currentTarget.parentElement as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmailTop(true);
    emailTopResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: emailListWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleEmailTopMouseMove = (e: MouseEvent) => {
      if (!isResizingEmailTop) return;

      const deltaX = e.clientX - emailTopResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / emailTopResizeStartRef.current.containerWidth) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, emailTopResizeStartRef.current.startLeftWidth + deltaPercentage));
      setEmailListWidth(newLeftWidth);
    };

    const handleEmailTopMouseUp = () => {
      setIsResizingEmailTop(false);
    };

    if (isResizingEmailTop) {
      document.addEventListener('mousemove', handleEmailTopMouseMove);
      document.addEventListener('mouseup', handleEmailTopMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailTopMouseMove);
      document.removeEventListener('mouseup', handleEmailTopMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmailTop]);

  // Handle System tab horizontal splitter resize
  const handleSystemResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = document.querySelector('[data-testid="system-tab-container"]') as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingSystem(true);
    systemResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: systemLeftWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleSystemMouseMove = (e: MouseEvent) => {
      if (!isResizingSystem) return;

      const container = document.querySelector('[data-testid="system-tab-container"]') as HTMLElement;
      if (!container) return;

      const containerRect = container.getBoundingClientRect();
      const deltaX = e.clientX - systemResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / containerRect.width) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, systemResizeStartRef.current.startLeftWidth + deltaPercentage));
      setSystemLeftWidth(newLeftWidth);
    };

    const handleSystemMouseUp = () => {
      setIsResizingSystem(false);
    };

    if (isResizingSystem) {
      document.addEventListener('mousemove', handleSystemMouseMove);
      document.addEventListener('mouseup', handleSystemMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleSystemMouseMove);
      document.removeEventListener('mouseup', handleSystemMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingSystem, systemLeftWidth]);

  // Handle Email bottom section horizontal splitter resize
  const handleEmailBottomResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = e.currentTarget.parentElement as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmailBottom(true);
    emailBottomResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: emailBottomChatbotWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleEmailBottomMouseMove = (e: MouseEvent) => {
      if (!isResizingEmailBottom) return;

      const deltaX = e.clientX - emailBottomResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / emailBottomResizeStartRef.current.containerWidth) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, emailBottomResizeStartRef.current.startLeftWidth + deltaPercentage));
      setEmailBottomChatbotWidth(newLeftWidth);
    };

    const handleEmailBottomMouseUp = () => {
      setIsResizingEmailBottom(false);
    };

    if (isResizingEmailBottom) {
      document.addEventListener('mousemove', handleEmailBottomMouseMove);
      document.addEventListener('mouseup', handleEmailBottomMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailBottomMouseMove);
      document.removeEventListener('mouseup', handleEmailBottomMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmailBottom]);

  return (
    <div
      className="h-screen bg-gradient-to-br from-background to-secondary/30 flex flex-col"
      data-testid="dashboard-layout"
    >
      <TopBar />

      <div
        className="container mx-auto px-4 py-6 flex-1 flex flex-col h-full min-h-0"
        data-testid="dashboard-container"
      >
        <Tabs value={activeTab} onValueChange={setActiveTab} className="flex-1 flex flex-col min-h-0">
          <TabsList className="grid w-full max-w-3xl grid-cols-5 mb-4">
            <TabsTrigger value="email">Email</TabsTrigger>
            <TabsTrigger value="accounts">Accounts</TabsTrigger>
            <TabsTrigger value="jobs">Jobs</TabsTrigger>
            <TabsTrigger value="models">Models</TabsTrigger>
            <TabsTrigger value="system">System</TabsTrigger>
          </TabsList>

          {/* Email Tab */}
          <TabsContent value="email" className="flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden" data-testid="email-tab-container">
            {/* Top section - EmailList and EmailBody */}
            <div
              className="flex gap-6 overflow-hidden min-h-0"
              style={{ height: `${emailTopHeight}%` }}
            >
              {/* EmailList */}
              <div
                className="overflow-hidden min-h-0"
                style={{ width: `${emailListWidth}%` }}
              >
                <EmailList
                  currentFolder={currentFolder}
                  setCurrentFolder={setCurrentFolder}
                  onEmailSelect={setSelectedEmailContext}
                  pendingSelectUid={pendingDeepLink?.uid ?? null}
                  pendingSelectFolder={pendingDeepLink?.folder}
                  pendingSelectAccountId={pendingDeepLink?.accountId}
                  onPendingSelectConsumed={() => setPendingDeepLink(null)}
                />
              </div>

              {/* Horizontal Splitter between EmailList and EmailBody */}
              <div
                className={`
                  relative w-4 px-1 bg-muted/30 cursor-ew-resize flex items-center justify-center
                  hover:bg-muted/50 transition-colors duration-150 select-none flex-shrink-0 h-full
                  ${isResizingEmailTop ? 'bg-primary/20' : ''}
                `}
                onMouseDown={handleEmailTopResizeStart}
                title="Drag to resize panels"
              >
                <GripVertical className="h-4 w-4 text-muted-foreground pointer-events-none" />
              </div>

              {/* EmailBody */}
              <div
                className="overflow-hidden min-h-0"
                style={{ width: `${100 - emailListWidth}%` }}
              >
                <EmailBody
                  currentFolder={currentFolder}
                  selectedEmailContext={selectedEmailContext}
                />
              </div>
            </div>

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

            {/* Bottom section - Chatbot and McpTools */}
            <div
              className="flex gap-6 overflow-hidden min-h-0"
              style={{ height: `${100 - emailTopHeight}%` }}
            >
              {/* Chatbot */}
              <div
                className="overflow-hidden min-h-0"
                style={{ width: `${emailBottomChatbotWidth}%` }}
              >
                {accountsLoading || !currentAccount ? (
                  <div className="flex items-center justify-center h-full bg-card rounded-lg border">
                    <p className="text-muted-foreground">Loading account...</p>
                  </div>
                ) : (
                  <ChatbotPanel
                    currentFolder={currentFolder}
                    accountId={currentAccount.id}
                  />
                )}
              </div>

              {/* Vertical Splitter between Chatbot and McpTools */}
              <div
                className={`
                  relative w-4 px-1 bg-muted/30 cursor-ew-resize flex items-center justify-center
                  hover:bg-muted/50 transition-colors duration-150 select-none flex-shrink-0
                  ${isResizingEmailBottom ? 'bg-primary/20' : ''}
                `}
                onMouseDown={handleEmailBottomResizeStart}
                title="Drag to resize panels"
              >
                <GripVertical className="h-4 w-4 text-muted-foreground pointer-events-none" />
              </div>

              {/* McpTools */}
              <div
                className="overflow-hidden min-h-0 flex flex-col"
                style={{ width: `${100 - emailBottomChatbotWidth}%` }}
              >
                <McpTools
                  currentFolder={currentFolder}
                  selectedEmailContext={selectedEmailContext}
                />
              </div>
            </div>
          </TabsContent>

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

      {/* Account Form Dialog */}
      <AccountFormDialog
        open={accountFormOpen}
        onOpenChange={setAccountFormOpen}
        account={selectedAccount}
        onSuccess={() => {
          refreshAccounts();
          setAccountFormOpen(false);
          setSelectedAccount(null);
        }}
      />
    </div>
  );
};

export default Dashboard;
