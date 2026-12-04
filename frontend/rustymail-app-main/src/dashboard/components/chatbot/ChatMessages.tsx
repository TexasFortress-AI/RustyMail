// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The conversation: the empty-state quick replies, each message, the streaming reply and the typing indicator.

import React from 'react';
import { Bot, User, Mail, Folder } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { PendingActions } from '@/dashboard/components/PendingActions';
import type { ChatMessage } from '@/types';
import type { useChatbotMutation } from '@/dashboard/api/hooks';

interface ChatMessagesProps {
  messages: ChatMessage[];
  handleQuickReplyClick: (text: string) => void;
  streamingMessage: ChatMessage | null;
  isStreaming: boolean;
  chatbotMutation: ReturnType<typeof useChatbotMutation>;
  messagesEndRef: React.RefObject<HTMLDivElement | null>;
}

export const ChatMessages: React.FC<ChatMessagesProps> = ({
  messages,
  handleQuickReplyClick,
  streamingMessage,
  isStreaming,
  chatbotMutation,
  messagesEndRef,
}) => {
  return (
    <div
      className="overflow-y-auto p-4 space-y-4 flex-1 min-h-0"
      data-testid="chatbot-messages"
    >
      {messages.length === 0 ? (
        <div className="h-full flex flex-col items-center justify-center text-center px-4 text-muted-foreground">
          <Bot className="h-12 w-12 mb-3 text-primary/40" />
          <p className="text-sm">Ask about your emails, check specific folders, or find messages from particular senders.</p>
          <div className="flex flex-wrap gap-2 mt-4 justify-center">
            <Badge 
              variant="outline" 
              className="cursor-pointer bg-accent/50 hover:bg-accent/80"
              onClick={() => handleQuickReplyClick("How many unread emails do I have?")}
            >
              How many unread emails do I have?
            </Badge>
            <Badge 
              variant="outline" 
              className="cursor-pointer bg-accent/50 hover:bg-accent/80"
              onClick={() => handleQuickReplyClick("Show me my 5 most recent emails")}
            >
              Show recent emails
            </Badge>
            <Badge 
              variant="outline" 
              className="cursor-pointer bg-accent/50 hover:bg-accent/80"
              onClick={() => handleQuickReplyClick("Check my inbox folder")}
            >
              Check inbox
            </Badge>
          </div>
        </div>
      ) : (
        <>
          {messages.map((message) => (
            <div 
              key={message.id} 
              className={`flex ${message.type === 'user' ? 'justify-end' : 'justify-start'}`}
            >
              <div 
                className={`
                  max-w-[85%] rounded-lg p-3 
                  ${
                    message.type === 'user' 
                      ? 'bg-primary text-primary-foreground ml-4'
                      : 'bg-card border mr-4'
                  }
                `}
                data-testid={`chatbot-message-${message.type}`}
              >
                <div className="flex items-center gap-2 mb-1 text-xs opacity-70">
                  {message.type === 'user' ? (
                    <User className="h-3.5 w-3.5" />
                  ) : (
                    <Bot className="h-3.5 w-3.5" />
                  )}
                  <span>
                    {message.type === 'user' ? 'You' : 'AI Assistant'}
                  </span>
                </div>
                    
                <div className="text-sm whitespace-pre-line">
                  {message.text}
                </div>

                {message.pendingActions && message.pendingActions.length > 0 && (
                  <PendingActions actions={message.pendingActions} />
                )}
                    
                {/* Email data display */}
                {message.emailData && (
                  <div className="mt-3 pt-3 border-t border-border/50">
                    {message.emailData.messages && message.emailData.messages.length > 0 && (
                      <div className="space-y-2">
                        {message.emailData.messages.map((email, index) => (
                          <div key={email.id} className="text-xs p-2 rounded bg-muted/30 border">
                            <div className="flex items-center gap-1 mb-1">
                              <Mail className="h-3 w-3 text-primary" />
                              <span className="font-medium">{email.from}</span>
                            </div>
                            <div className="font-medium">{email.subject}</div>
                            <div className="opacity-70 text-[10px] mt-1">
                              {new Date(email.date).toLocaleString()}
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                        
                    {message.emailData.folders && message.emailData.folders.length > 0 && (
                      <div className="grid grid-cols-2 gap-2">
                        {message.emailData.folders.map((folder) => (
                          <div key={folder.name} className="text-xs p-2 rounded bg-muted/30 border flex items-center">
                            <Folder className="h-3 w-3 text-primary mr-1" />
                            <span>
                              <span className="font-medium">{folder.name}</span>
                              <span className="ml-1">({folder.unreadCount}/{folder.count})</span>
                            </span>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                )}
                    
                {/* Follow-up suggestions */}
                {message.followupSuggestions && message.followupSuggestions.length > 0 && (
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {message.followupSuggestions.map((suggestion, index) => (
                      <Badge 
                        key={index}
                        variant="outline" 
                        className="cursor-pointer bg-accent/50 hover:bg-accent/80 text-[10px]"
                        onClick={() => handleQuickReplyClick(suggestion)}
                      >
                        {suggestion}
                      </Badge>
                    ))}
                  </div>
                )}
              </div>
            </div>
          ))}
              
          {/* Typing indicator when loading */}
          {(chatbotMutation.isPending || (isStreaming && !streamingMessage?.text)) && (
            <div className="flex justify-start">
              <div className="bg-card border rounded-lg p-3 max-w-[85%] mr-4">
                <div className="flex items-center gap-2">
                  <Bot className="h-4 w-4" />
                  <div className="flex space-x-1">
                    <div className="h-2 w-2 rounded-full bg-primary animate-pulse" style={{ animationDelay: '0s' }}></div>
                    <div className="h-2 w-2 rounded-full bg-primary animate-pulse" style={{ animationDelay: '0.2s' }}></div>
                    <div className="h-2 w-2 rounded-full bg-primary animate-pulse" style={{ animationDelay: '0.4s' }}></div>
                  </div>
                </div>
              </div>
            </div>
          )}
              
          <div ref={messagesEndRef} />
        </>
      )}
    </div>
  );
};
