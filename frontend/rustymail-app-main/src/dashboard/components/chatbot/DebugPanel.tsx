// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The collapsible debug view of the last chatbot request and response.

import React from 'react';
import { Copy, Bug, CheckCircle, AlertCircle, XCircle, ChevronDown, ChevronUp } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { toast } from '@/hooks/use-toast';
import type { DebugInfo } from './debugInfo';

interface DebugPanelProps {
  debugInfo: DebugInfo;
  debugPanelOpen: boolean;
  setDebugPanelOpen: React.Dispatch<React.SetStateAction<boolean>>;
}

export const DebugPanel: React.FC<DebugPanelProps> = ({
  debugInfo,
  debugPanelOpen,
  setDebugPanelOpen,
}) => {
  return (
    <Collapsible open={debugPanelOpen} onOpenChange={setDebugPanelOpen} className="border-t">
      <CollapsibleTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          className="w-full h-8 flex items-center justify-between px-4 hover:bg-accent/50"
        >
          <div className="flex items-center gap-2 text-xs">
            <Bug className="h-3.5 w-3.5" />
            <span className="font-medium">Debug Information</span>
            {debugInfo.error && (
              <XCircle className="h-3.5 w-3.5 text-destructive" />
            )}
            {!debugInfo.error && debugInfo.response && (
              <CheckCircle className="h-3.5 w-3.5 text-green-500" />
            )}
            {!debugInfo.error && !debugInfo.response && (
              <AlertCircle className="h-3.5 w-3.5 text-yellow-500" />
            )}
          </div>
          {debugPanelOpen ? (
            <ChevronUp className="h-3.5 w-3.5" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" />
          )}
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="px-4 pb-3 max-h-60 overflow-y-auto bg-muted/30">
        <div className="space-y-3 text-xs">
          {/* Timestamp */}
          <div className="flex items-center gap-2 pt-2 pb-1 border-b">
            <span className="font-medium text-muted-foreground">Timestamp:</span>
            <span className="font-mono">{new Date(debugInfo.timestamp).toLocaleString()}</span>
          </div>

          {/* Request */}
          <div>
            <div className="font-medium mb-1 flex items-center gap-2">
              <span>Request:</span>
              <Button
                variant="ghost"
                size="sm"
                className="h-5 px-1"
                onClick={() => {
                  navigator.clipboard.writeText(JSON.stringify(debugInfo.request, null, 2));
                  toast({ description: "Request copied to clipboard" });
                }}
              >
                <Copy className="h-3 w-3" />
              </Button>
            </div>
            <pre className="bg-card border rounded p-2 overflow-x-auto text-[10px] font-mono">
              {JSON.stringify(debugInfo.request, null, 2)}
            </pre>
          </div>

          {/* Response */}
          {debugInfo.response && (
            <div>
              <div className="font-medium mb-1 flex items-center gap-2">
                <CheckCircle className="h-3 w-3 text-green-500" />
                <span>Response:</span>
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-5 px-1"
                  onClick={() => {
                    navigator.clipboard.writeText(JSON.stringify(debugInfo.response, null, 2));
                    toast({ description: "Response copied to clipboard" });
                  }}
                >
                  <Copy className="h-3 w-3" />
                </Button>
              </div>
              <pre className="bg-card border rounded p-2 overflow-x-auto text-[10px] font-mono">
                {JSON.stringify(debugInfo.response, null, 2)}
              </pre>
            </div>
          )}

          {/* Error */}
          {debugInfo.error && (
            <div>
              <div className="font-medium mb-1 flex items-center gap-2 text-destructive">
                <XCircle className="h-3 w-3" />
                <span>Error:</span>
              </div>
              <div className="bg-destructive/10 border border-destructive/30 rounded p-2 text-destructive">
                {debugInfo.error}
              </div>
            </div>
          )}
        </div>
      </CollapsibleContent>
    </Collapsible>
  );
};
