// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Keeping the chat conversation in the browser's localStorage.

import type { ChatMessage } from '@/types';

// Load conversation from localStorage
export const loadConversation = (): ChatMessage[] => {
  try {
    const saved = localStorage.getItem('chatConversation');
    return saved ? JSON.parse(saved) : [];
  } catch (e) {
    console.error('Failed to load conversation:', e);
    return [];
  }
};

// Save conversation to localStorage
export const saveConversation = (messages: ChatMessage[]): void => {
  try {
    localStorage.setItem('chatConversation', JSON.stringify(messages));
  } catch (e) {
    console.error('Failed to save conversation:', e);
  }
};
