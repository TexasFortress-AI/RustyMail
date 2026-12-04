// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.


import React, { useState, useRef, useEffect } from 'react';
import { Card, CardContent } from '@/components/ui/card';
import { Separator } from '@/components/ui/separator';
import { useChatbotMutation, useMcpTools } from '@/dashboard/api/hooks';
import { useSSEChatbot } from '@/dashboard/api/useSSEChatbot';
import { ChatMessage, ChatbotQuery } from '@/types';
import { v4 as uuidv4 } from 'uuid';
import { toast } from '@/hooks/use-toast';
import { loadConversation, saveConversation } from './chatbot/conversationStorage';
import type { DebugInfo } from './chatbot/debugInfo';
import { useConversationExport } from './chatbot/useConversationExport';
import { ChatHeader } from './chatbot/ChatHeader';
import { ChatMessages } from './chatbot/ChatMessages';
import { ToolsSettingsPanel } from './chatbot/ToolsSettingsPanel';
import { DebugPanel } from './chatbot/DebugPanel';
import { ChatInputForm } from './chatbot/ChatInputForm';

interface ChatbotPanelProps {
  currentFolder?: string;
  accountId?: string;
}

const ChatbotPanel: React.FC<ChatbotPanelProps> = ({ currentFolder, accountId }) => {
  const [inputText, setInputText] = useState('');
  const [messages, setMessages] = useState<ChatMessage[]>(loadConversation);
  const [conversationId, setConversationId] = useState<string | undefined>(undefined);
  const [useStreaming, setUseStreaming] = useState(false); // Temporarily disable SSE streaming - use HTTP POST
  const [streamingMessage, setStreamingMessage] = useState<ChatMessage | null>(null);
  const messagesEndRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  // Debug mode state
  const [debugMode, setDebugMode] = useState(() => {
    return localStorage.getItem('chatbot-debug-mode') === 'true';
  });
  const [debugInfo, setDebugInfo] = useState<DebugInfo | null>(null);
  const [debugPanelOpen, setDebugPanelOpen] = useState(false);

  // MCP Tools settings state
  const [settingsPanelOpen, setSettingsPanelOpen] = useState(false);
      const [enabledToolsets, setEnabledToolsets] = useState(() => {
    try {
      const saved = localStorage.getItem('chatbot-enabled-toolsets');
      if (saved) {
        return JSON.parse(saved);
      }
    } catch {
      // ignore and use default
    }
    return { lowLevel: false, highLevel: true };
  });

    const chatbotMutation = useChatbotMutation();

      const { data: lowLevelToolsData } = useMcpTools('low-level');
  const { data: highLevelToolsData } = useMcpTools('high-level');

  const { streamQuery, isStreaming } = useSSEChatbot({
    onStart: (convId) => {
      setConversationId(convId);
    },
    onContent: (text, partial) => {
      // Update the streaming message with new content
      setStreamingMessage(prev => prev ? {
        ...prev,
        text
      } : null);
    },
    onComplete: (response) => {
      // Finalize the message with complete data
      if (streamingMessage) {
        const finalMessage: ChatMessage = {
          ...streamingMessage,
          text: response.text,
          emailData: response.emailData,
          followupSuggestions: response.followupSuggestions,
          pendingActions: response.pendingActions
        };
        setMessages(prev => {
          // Replace the streaming message with the final one
          const newMessages = [...prev];
          newMessages[newMessages.length - 1] = finalMessage;
          return newMessages;
        });
        setStreamingMessage(null);
      }
    },
    onError: (error) => {
      setStreamingMessage(null);
      // Add error message to conversation
      const errorMessage: ChatMessage = {
        id: uuidv4(),
        type: 'ai',
        text: 'Sorry, I encountered an error processing your request. Please try again.',
        timestamp: new Date().toISOString()
      };
      setMessages(prev => [...prev, errorMessage]);
    }
  });
  
  // Save conversation whenever messages change
  useEffect(() => {
    saveConversation(messages);
  }, [messages]);
  
  // Scroll to bottom whenever messages change
  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);
  
  // Focus input on mount
  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  // Persist debug mode to localStorage
  useEffect(() => {
    localStorage.setItem('chatbot-debug-mode', String(debugMode));
  }, [debugMode]);

  // Persist enabled tools to localStorage
    useEffect(() => {
    try {
      localStorage.setItem('chatbot-enabled-toolsets', JSON.stringify(enabledToolsets));
    } catch (e) {
      console.error('Failed to save enabled toolsets:', e);
    }
  }, [enabledToolsets]);

  // Clear conversation when account changes
  const prevAccountIdRef = useRef<string | undefined>(accountId);
  useEffect(() => {
    // Only clear if account actually changed (not on initial mount)
    if (prevAccountIdRef.current && prevAccountIdRef.current !== accountId && messages.length > 0) {
      setMessages([]);
      setConversationId(undefined);
      localStorage.removeItem('chatConversation');
    }
    prevAccountIdRef.current = accountId;
  }, [accountId, messages.length]); // React when accountId changes

  
  // Handle form submission
  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

            if (!inputText.trim()) return;

    const enabledToolsList: string[] = [];
    if (enabledToolsets.lowLevel && lowLevelToolsData) {
      console.log("Adding LOW LEVEL tools to the list.");
      enabledToolsList.push(...lowLevelToolsData.tools.map(t => t.name));
    }
    if (enabledToolsets.highLevel && highLevelToolsData) {
      console.log("Adding HIGH LEVEL tools to the list.");
      enabledToolsList.push(...highLevelToolsData.tools.map(t => t.name));
    }
    console.log("Final enabledToolsList being sent:", enabledToolsList);

    const queryText = inputText;

    setInputText('');

    const userMessage: ChatMessage = {
      id: uuidv4(),
      type: 'user',
      text: queryText,
      timestamp: new Date().toISOString(),
    };
    setMessages(prev => [...prev, userMessage]);

    if (useStreaming) {
      // Use SSE streaming
      const aiMessage: ChatMessage = {
        id: uuidv4(),
        type: 'ai',
        text: '',
        timestamp: new Date().toISOString()
      };
      setStreamingMessage(aiMessage);
      setMessages(prev => [...prev, aiMessage]);

      // Stream the query
      await streamQuery(queryText, conversationId);
    } else {
      // Use traditional HTTP POST
      const enabledToolsList: string[] = [];
      if (enabledToolsets.lowLevel && lowLevelToolsData) {
        enabledToolsList.push(...lowLevelToolsData.tools.map(t => t.name));
      }
      if (enabledToolsets.highLevel && highLevelToolsData) {
        enabledToolsList.push(...highLevelToolsData.tools.map(t => t.name));
      }

      const request: ChatbotQuery = {
        query: queryText,
        conversation_id: conversationId,
        current_folder: currentFolder,
        account_id: accountId,
        enabled_tools: enabledToolsList.length > 0 ? enabledToolsList : undefined,
      };

      // Capture debug info if debug mode is enabled
      if (debugMode) {
        setDebugInfo({
          request,
          response: null,
          timestamp: new Date().toISOString()
        });
      }

      chatbotMutation.mutate(
        request,
        {
          onSuccess: (response) => {
            // Update debug info with response
            if (debugMode) {
              setDebugInfo(prev => prev ? { ...prev, response } : null);
            }

            // Add AI response to the conversation
            const aiMessage: ChatMessage = {
              id: uuidv4(),
              type: 'ai',
              text: response.text,
              timestamp: new Date().toISOString(),
              emailData: response.emailData,
              followupSuggestions: response.followupSuggestions,
          pendingActions: response.pendingActions
            };

            setMessages(prev => [...prev, aiMessage]);
            setConversationId(response.conversation_id);
          },
          onError: (error) => {
            // Update debug info with error
            if (debugMode) {
              setDebugInfo(prev => prev ? {
                ...prev,
                error: error instanceof Error ? error.message : "Failed to get response"
              } : null);
            }

            // Show error toast
            toast({
              title: "Chatbot Error",
              description: error instanceof Error ? error.message : "Failed to get response",
              variant: "destructive",
            });

            // Add error message to conversation
            const errorMessage: ChatMessage = {
              id: uuidv4(),
              type: 'ai',
              text: 'Sorry, I encountered an error processing your request. Please try again.',
              timestamp: new Date().toISOString()
            };

            setMessages(prev => [...prev, errorMessage]);
          }
        }
      );
    }
  };
  
  // Handle quick reply click
  const handleQuickReplyClick = (text: string) => {
    setInputText(text);
    inputRef.current?.focus();
  };
  
  // Clear conversation
  const handleClearConversation = () => {
    setMessages([]);
    setConversationId(undefined);
    localStorage.removeItem('chatConversation');
    toast({
      description: "Conversation cleared",
    });
  };

  // Export conversation as text
  const { handleExportText, handleExportJSON, handleCopyToClipboard } = useConversationExport(messages);

  return (
    <Card className="shadow-sm transition-all duration-200 animate-fade-in glass-panel h-full flex flex-col" data-testid="chatbot-panel">
      <ChatHeader accountId={accountId} currentFolder={currentFolder} debugMode={debugMode} setDebugMode={setDebugMode} settingsPanelOpen={settingsPanelOpen} setSettingsPanelOpen={setSettingsPanelOpen} messages={messages} handleExportText={handleExportText} handleExportJSON={handleExportJSON} handleCopyToClipboard={handleCopyToClipboard} handleClearConversation={handleClearConversation} />
      
      <CardContent className="p-0 flex-1 flex flex-col min-h-0">
        <ChatMessages messages={messages} handleQuickReplyClick={handleQuickReplyClick} streamingMessage={streamingMessage} isStreaming={isStreaming} chatbotMutation={chatbotMutation} messagesEndRef={messagesEndRef} />

        {/* MCP Tools Settings Panel */}
        <ToolsSettingsPanel settingsPanelOpen={settingsPanelOpen} setSettingsPanelOpen={setSettingsPanelOpen} enabledToolsets={enabledToolsets} setEnabledToolsets={setEnabledToolsets} />

        {/* Debug Panel */}
        {debugMode && debugInfo && (
          <DebugPanel debugInfo={debugInfo} debugPanelOpen={debugPanelOpen} setDebugPanelOpen={setDebugPanelOpen} />
        )}

        <Separator />

        <ChatInputForm handleSubmit={handleSubmit} inputRef={inputRef} inputText={inputText} setInputText={setInputText} isStreaming={isStreaming} chatbotMutation={chatbotMutation} />
      </CardContent>
    </Card>
  );
};

export default ChatbotPanel;
