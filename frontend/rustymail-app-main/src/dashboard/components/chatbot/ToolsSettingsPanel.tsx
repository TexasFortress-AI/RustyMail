// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The collapsible MCP tools settings in the chat panel.

import React from 'react';
import { ChevronDown, ChevronUp, Settings } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';

interface ToolsSettingsPanelProps {
  settingsPanelOpen: boolean;
  setSettingsPanelOpen: React.Dispatch<React.SetStateAction<boolean>>;
  enabledToolsets: { lowLevel: boolean; highLevel: boolean };
  setEnabledToolsets: React.Dispatch<React.SetStateAction<{ lowLevel: boolean; highLevel: boolean }>>;
}

export const ToolsSettingsPanel: React.FC<ToolsSettingsPanelProps> = ({
  settingsPanelOpen,
  setSettingsPanelOpen,
  enabledToolsets,
  setEnabledToolsets,
}) => {
  return (
    <Collapsible open={settingsPanelOpen} onOpenChange={setSettingsPanelOpen} className="border-t">
      <CollapsibleTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          className="w-full h-8 flex items-center justify-between px-4 hover:bg-accent/50"
        >
          <div className="flex items-center gap-2 text-xs">
            <Settings className="h-3.5 w-3.5" />
            <span className="font-medium">MCP Tool Settings</span>
          </div>
          {settingsPanelOpen ? (
            <ChevronUp className="h-3.5 w-3.5" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" />
          )}
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="px-4 pb-3 max-h-60 overflow-y-auto bg-muted/30">
        <div className="space-y-4 py-2">
          <div className="flex items-center space-x-2">
            <Checkbox
              id="low-level-tools"
              checked={enabledToolsets.lowLevel}
              onCheckedChange={(checked) => {
                setEnabledToolsets(prev => ({ ...prev, lowLevel: !!checked }));
              }}
            />
            <label
              htmlFor="low-level-tools"
              className="text-xs font-medium leading-none peer-disabled:cursor-not-allowed peer-disabled:opacity-70"
            >
              Low-Level Tools
            </label>
          </div>
          <div className="flex items-center space-x-2">
            <Checkbox
              id="high-level-tools"
              checked={enabledToolsets.highLevel}
              onCheckedChange={(checked) => {
                setEnabledToolsets(prev => ({ ...prev, highLevel: !!checked }));
              }}
            />
            <label
              htmlFor="high-level-tools"
              className="text-xs font-medium leading-none peer-disabled:cursor-not-allowed peer-disabled:opacity-70"
            >
              High-Level AI Tools
            </label>
          </div>
        </div>
      </CollapsibleContent>
    </Collapsible>
  );
};
