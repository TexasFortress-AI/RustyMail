// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Email API client for SMTP operations

import { config } from '../config';
import { authFetch } from './authFetch';

const API_BASE = `${config.api.baseUrl}/dashboard`;

export interface SendEmailRequest {
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  body: string;
  body_html?: string;
}

export interface SendEmailResponse {
  queue_id?: number;
  success: boolean;
  message_id?: string;
  message: string;
}

export interface DraftReplyRequest {
  email_uid: number;
  folder: string;
  account_id: string;
  instructions?: string;
}

export interface DraftReplyResponse {
  success: boolean;
  data?: {
    draft: string;
    saved_to?: string;
  };
  error?: string;
}

export interface SuggestInstructionsRequest {
  subject: string;
  from: string;
  body_preview: string;
}

export interface SuggestInstructionsResponse {
  success: boolean;
  instruction?: string;
  error?: string;
}

export const emailsApi = {
  // Suggest reply instructions based on email content
  suggestReplyInstructions: async (request: SuggestInstructionsRequest): Promise<SuggestInstructionsResponse> => {
    const url = `${API_BASE}/chatbot/query`;

    const prompt = `Based on this email, suggest a brief instruction (1-2 sentences) for how to reply. Just provide the instruction, nothing else.

From: ${request.from}
Subject: ${request.subject}
Body preview: ${request.body_preview.substring(0, 500)}`;

    try {
      const response = await authFetch(url, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          query: prompt,
          enabled_tools: [], // No tools needed, just text generation
        }),
      });

      if (!response.ok) {
        return { success: false, error: 'Failed to generate suggestion' };
      }

      const data = await response.json();
      return {
        success: true,
        instruction: data.text || 'Write a professional reply',
      };
    } catch {
      return { success: false, error: 'Failed to generate suggestion' };
    }
  },

  // Draft a reply email using AI
  draftReply: async (request: DraftReplyRequest): Promise<DraftReplyResponse> => {
    const url = `${API_BASE}/mcp/execute?variant=high-level`;

    const response = await authFetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        tool: 'draft_reply',
        parameters: {
          email_uid: request.email_uid,
          folder: request.folder,
          account_id: request.account_id,
          instruction: request.instructions,
        },
      }),
    });

    if (!response.ok) {
      const errorText = await response.text();
      throw new Error(`Failed to draft reply: ${response.status} ${errorText}`);
    }

    return response.json();
  },

  // Check only the local queue. A timeout must never trigger another send.
  waitForSubmission: async (id: number, account: string): Promise<'sent' | 'failed' | 'unknown'> => {
    const query = new URLSearchParams({ account_email: account });
    for (const delay of [1500, 2500, 4000, 5000, 7000, 10000, 15000, 15000]) {
      await new Promise(resolve => setTimeout(resolve, delay));
      try {
        const result = await authFetch(`${API_BASE}/emails/send/${id}?${query}`, {signal: AbortSignal.timeout(5000)});
        if (!result.ok) break;
        const status = await result.json();
        if (status === 'sent' || status === 'failed') return status;
      } catch {
        break;
      }
    }
    return 'unknown';
  },

  sendEmail: async (
    request: SendEmailRequest,
    accountEmail?: string
  ): Promise<SendEmailResponse> => {
    const params = new URLSearchParams();
    if (accountEmail) {
      params.append('account_email', accountEmail);
    }

    const url = `${API_BASE}/emails/send${params.toString() ? `?${params}` : ''}`;

    // Bound the queue request independently of the later SMTP submission.
    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), 60000); // 60 second timeout

    try {
      const response = await authFetch(url, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify(request),
        signal: controller.signal,
      });

      if (!response.ok) {
        throw new Error('Couldn’t queue the message. Check your account and try again.');
      }

      return response.json();
    } finally {
      clearTimeout(timeoutId);
    }
  },
};
