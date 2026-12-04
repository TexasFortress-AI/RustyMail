// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The chat panel's header: title, account and folder badges, debug and settings toggles, and the conversation menu.

import React from 'react';
import { Bot, Folder, Download, Copy, Trash2, Bug, CheckCircle, AlertCircle, Settings, MoreHorizontal } from 'lucide-react';
import { CardHeader, CardTitle } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import type { ChatMessage } from '@/types';

interface ChatHeaderProps {
  accountId: string | undefined;
  currentFolder: string | undefined;
  debugMode: boolean;
  setDebugMode: React.Dispatch<React.SetStateAction<boolean>>;
  settingsPanelOpen: boolean;
  setSettingsPanelOpen: React.Dispatch<React.SetStateAction<boolean>>;
  messages: ChatMessage[];
  handleExportText: () => void;
  handleExportJSON: () => void;
  handleCopyToClipboard: () => Promise<void>;
  handleClearConversation: () => void;
}

export const ChatHeader: React.FC<ChatHeaderProps> = ({
  accountId,
  currentFolder,
  debugMode,
  setDebugMode,
  settingsPanelOpen,
  setSettingsPanelOpen,
  messages,
  handleExportText,
  handleExportJSON,
  handleCopyToClipboard,
  handleClearConversation,
}) => {
  return (
    <CardHeader className="pb-2">
      <div className="flex items-center justify-between">
        <CardTitle className="text-lg font-medium flex items-center gap-2 flex-wrap">
          <span className="flex items-center">
            <Bot className="h-5 w-5 mr-2 text-primary" />
            Email Assistant
          </span>
          {/* Account context badge */}
          {accountId ? (
            <Badge variant="default" className="text-xs font-normal flex items-center gap-1">
              <CheckCircle className="h-3 w-3" />
              {accountId}
            </Badge>
          ) : (
            <Badge variant="secondary" className="text-xs font-normal flex items-center gap-1">
              <AlertCircle className="h-3 w-3" />
              No Account
            </Badge>
          )}
          {/* Folder context badge */}
          {currentFolder && (
            <Badge variant="outline" className="text-xs font-normal flex items-center gap-1">
              <Folder className="h-3 w-3" />
              {currentFolder}
            </Badge>
          )}
        </CardTitle>

        <div className="flex items-center gap-2">
          {/* Debug toggle */}
          <Button
            variant={debugMode ? "default" : "ghost"}
            size="sm"
            className="h-7 px-2"
            onClick={() => setDebugMode(!debugMode)}
          >
            <Bug className="h-4 w-4" />
          </Button>

          {/* Settings toggle */}
          <Button
            variant={"ghost"} // Decide on active variant later
            size="sm"
            className="h-7 px-2"
            onClick={() => setSettingsPanelOpen(!settingsPanelOpen)}
          >
            <Settings className="h-4 w-4" />
          </Button>

          {messages.length > 0 && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="sm" className="h-7 w-7 p-0">
                  <MoreHorizontal className="h-4 w-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onClick={handleExportText}>
                  <Download className="mr-2 h-4 w-4" />
                  Export as Text
                </DropdownMenuItem>
                <DropdownMenuItem onClick={handleExportJSON}>
                  <Download className="mr-2 h-4 w-4" />
                  Export as JSON
                </DropdownMenuItem>
                <DropdownMenuItem onClick={handleCopyToClipboard}>
                  <Copy className="mr-2 h-4 w-4" />
                  Copy to Clipboard
                </DropdownMenuItem>
                <DropdownMenuItem onClick={handleClearConversation} className="text-destructive">
                  <Trash2 className="mr-2 h-4 w-4" />
                  Clear Conversation
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </div>
      </div>
    </CardHeader>
  );
};
