// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The folder picker in the email list header, with cached counts and last-sync times.

import React from 'react';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
import type { Account } from '../../../types';
import { formatFolderName } from './format';
import type { CachedFolderDetail, CachedFoldersResponse } from './types';

interface FolderSelectProps {
  currentAccount: Account | null;
  currentFolder: string;
  setCurrentFolder: (folder: string) => void;
  foldersLoading: boolean;
  foldersData: CachedFoldersResponse | undefined;
  getFolderDetail: (folderName: string) => CachedFolderDetail | undefined;
  formatSyncTime: (timestamp: string | null) => string | null;
}

export const FolderSelect: React.FC<FolderSelectProps> = ({
  currentAccount,
  currentFolder,
  setCurrentFolder,
  foldersLoading,
  foldersData,
  getFolderDetail,
  formatSyncTime,
}) => {
  return (
    <Select key={currentAccount?.id} value={currentFolder} onValueChange={setCurrentFolder}>
      {/* The closed picker shows the folder's name alone; counts and sync times are in the
          open list. It gives up width before anything else in the toolbar wraps. */}
      <SelectTrigger className="basis-24 grow max-w-[180px] min-w-24 h-8" title={formatFolderName(currentFolder)}>
        <SelectValue>{formatFolderName(currentFolder)}</SelectValue>
      </SelectTrigger>
      <SelectContent className="max-h-[80vh]">
        {foldersLoading ? (
          <SelectItem value={currentFolder} disabled>Loading folders...</SelectItem>
        ) : (foldersData?.folders && foldersData.folders.length > 0) ? (
          foldersData.folders.map((folder) => {
            const detail = getFolderDetail(folder);
            const syncTime = detail ? formatSyncTime(detail.last_sync) : null;
            return (
              <SelectItem key={folder} value={folder}>
                <span className="flex items-center gap-2">
                  {formatFolderName(folder)}
                  {detail && detail.total_messages > 0 && (
                    <span className="text-xs text-muted-foreground">
                      ({detail.cached_count.toLocaleString()} / {detail.total_messages.toLocaleString()})
                    </span>
                  )}
                  {syncTime && (
                    <span className="text-xs text-muted-foreground">
                      {syncTime}
                    </span>
                  )}
                </span>
              </SelectItem>
            );
          })
        ) : (
          <SelectItem value="INBOX">Inbox</SelectItem>
        )}
      </SelectContent>
    </Select>
  );
};
