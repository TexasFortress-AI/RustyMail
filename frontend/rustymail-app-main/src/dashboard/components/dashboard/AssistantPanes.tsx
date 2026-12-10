// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Email Assistant and the MCP Email Tools side by side, with the splitter between
// them. Both act on the folder and the mail chosen in the mail list.

import React from 'react';
import ChatbotPanel from '../ChatbotPanel';
import McpTools from '../McpTools';
import type { EmailContext } from '../EmailList';
import ColumnSplitter from './ColumnSplitter';
import type { Account } from '@/types';

interface AssistantPanesProps {
  // Share of the tab's height, in percent.
  heightPercent: number;
  // The assistant's share of the width, in percent.
  chatbotWidthPercent: number;
  isResizing: boolean;
  onResizeStart: (e: React.MouseEvent) => void;
  currentFolder: string;
  selectedEmailContext: EmailContext | undefined;
  accountsLoading: boolean;
  currentAccount: Account | null;
}

const AssistantPanes: React.FC<AssistantPanesProps> = ({
  heightPercent,
  chatbotWidthPercent,
  isResizing,
  onResizeStart,
  currentFolder,
  selectedEmailContext,
  accountsLoading,
  currentAccount,
}) => (
  <div className="flex gap-6 overflow-hidden min-h-0" style={{ height: `${heightPercent}%` }}>
    <div className="overflow-hidden min-h-0" style={{ width: `${chatbotWidthPercent}%` }}>
      {accountsLoading || !currentAccount ? (
        <div className="flex items-center justify-center h-full bg-card rounded-lg border">
          <p className="text-muted-foreground">Loading account...</p>
        </div>
      ) : (
        <ChatbotPanel currentFolder={currentFolder} accountId={currentAccount.id} />
      )}
    </div>

    <ColumnSplitter isResizing={isResizing} onResizeStart={onResizeStart} />

    <div className="overflow-hidden min-h-0 flex flex-col" style={{ width: `${100 - chatbotWidthPercent}%` }}>
      <McpTools currentFolder={currentFolder} selectedEmailContext={selectedEmailContext} />
    </div>
  </div>
);

export default AssistantPanes;
