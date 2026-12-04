// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The message box and Send button.

import React from 'react';
import { Send, Loader2 } from 'lucide-react';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import type { useChatbotMutation } from '@/dashboard/api/hooks';

interface ChatInputFormProps {
  handleSubmit: (e: React.FormEvent) => Promise<void>;
  inputRef: React.RefObject<HTMLInputElement | null>;
  inputText: string;
  setInputText: React.Dispatch<React.SetStateAction<string>>;
  isStreaming: boolean;
  chatbotMutation: ReturnType<typeof useChatbotMutation>;
}

export const ChatInputForm: React.FC<ChatInputFormProps> = ({
  handleSubmit,
  inputRef,
  inputText,
  setInputText,
  isStreaming,
  chatbotMutation,
}) => {
  return (
    <form onSubmit={handleSubmit} className="p-4 flex gap-2 flex-shrink-0" data-testid="chatbot-form">
      <Input
        ref={inputRef}
        value={inputText}
        onChange={(e) => setInputText(e.target.value)}
        placeholder="Type your message..."
        className="flex-1"
        disabled={chatbotMutation.isPending}
        data-testid="chatbot-input"
      />
      <Button
        type="submit"
        disabled={!inputText.trim() || chatbotMutation.isPending || isStreaming}
        data-testid="chatbot-send-button"
      >
        {(chatbotMutation.isPending || isStreaming) ? (
          <Loader2 className="h-4 w-4 animate-spin" />
        ) : (
          <Send className="h-4 w-4" />
        )}
        <span className="ml-2 hidden sm:inline">Send</span>
      </Button>
    </form>
  );
};
