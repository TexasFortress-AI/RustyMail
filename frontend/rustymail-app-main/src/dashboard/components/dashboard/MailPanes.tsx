// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The mail list and the reading pane side by side, with the splitter between them.

import React from 'react';
import EmailBody from '../EmailBody';
import EmailList, { EmailContext } from '../EmailList';
import ColumnSplitter from './ColumnSplitter';
import type { PendingDeepLink } from './useDeepLinkParams';

interface MailPanesProps {
  // Share of the tab's height, in percent.
  heightPercent: number;
  // The mail list's share of the width, in percent.
  listWidthPercent: number;
  isResizing: boolean;
  onResizeStart: (e: React.MouseEvent) => void;
  currentFolder: string;
  setCurrentFolder: (folder: string) => void;
  selectedEmailContext: EmailContext | undefined;
  onEmailSelect: (context: EmailContext | undefined) => void;
  pendingDeepLink: PendingDeepLink | null;
  onPendingDeepLinkConsumed: () => void;
  // The folder tree, in the layouts that show one to the left of the list.
  folderTree?: React.ReactNode;
}

const MailPanes: React.FC<MailPanesProps> = ({
  heightPercent,
  listWidthPercent,
  isResizing,
  onResizeStart,
  currentFolder,
  setCurrentFolder,
  selectedEmailContext,
  onEmailSelect,
  pendingDeepLink,
  onPendingDeepLinkConsumed,
  folderTree,
}) => (
  <div className="flex overflow-hidden min-h-0" style={{ height: `${heightPercent}%` }}>
    {folderTree}
    <div className="flex flex-1 overflow-hidden min-h-0 min-w-0">
    <div className="overflow-hidden min-h-0 min-w-[255px]" style={{ width: `${listWidthPercent}%` }}>
      <EmailList
        currentFolder={currentFolder}
        setCurrentFolder={setCurrentFolder}
        onEmailSelect={onEmailSelect}
        selectedUid={selectedEmailContext?.uid}
        pendingSelectUid={pendingDeepLink?.uid ?? null}
        pendingSelectFolder={pendingDeepLink?.folder}
        pendingSelectAccountId={pendingDeepLink?.accountId}
        onPendingSelectConsumed={onPendingDeepLinkConsumed}
      />
    </div>

    <ColumnSplitter isResizing={isResizing} onResizeStart={onResizeStart} className="h-full !w-2 !px-0" />

    <div className="overflow-hidden min-h-0 min-w-[260px]" style={{ width: `${100 - listWidthPercent}%` }}>
      <EmailBody currentFolder={currentFolder} selectedEmailContext={selectedEmailContext} />
    </div>
    </div>
  </div>
);

export default MailPanes;
