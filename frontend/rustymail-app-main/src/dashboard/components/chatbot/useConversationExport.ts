// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Exporting the conversation as text or JSON, or copying it to the clipboard.

import { toast } from '@/hooks/use-toast';
import type { ChatMessage } from '@/types';

export function useConversationExport(messages: ChatMessage[]) {
  const handleExportText = () => {
    const text = messages.map(msg => {
      const sender = msg.type === 'user' ? 'You' : 'AI Assistant';
      const timestamp = new Date(msg.timestamp).toLocaleString();
      return `[${timestamp}] ${sender}: ${msg.text}`;
    }).join('\n\n');

    const blob = new Blob([text], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `chat-export-${new Date().toISOString().split('T')[0]}.txt`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);

    toast({
      description: "Conversation exported as text file",
    });
  };

  // Export conversation as JSON
  const handleExportJSON = () => {
    const json = JSON.stringify(messages, null, 2);
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `chat-export-${new Date().toISOString().split('T')[0]}.json`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);

    toast({
      description: "Conversation exported as JSON file",
    });
  };

  // Copy conversation to clipboard
  const handleCopyToClipboard = async () => {
    const text = messages.map(msg => {
      const sender = msg.type === 'user' ? 'You' : 'AI Assistant';
      return `${sender}: ${msg.text}`;
    }).join('\n\n');

    try {
      await navigator.clipboard.writeText(text);
      toast({
        description: "Conversation copied to clipboard",
      });
    } catch (err) {
      toast({
        description: "Failed to copy to clipboard",
        variant: "destructive",
      });
    }
  };

  return { handleExportText, handleExportJSON, handleCopyToClipboard };
}
