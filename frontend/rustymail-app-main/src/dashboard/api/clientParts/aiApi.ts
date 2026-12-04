// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Dashboard API calls: the chatbot, AI providers and models, MCP tools, model configurations.

import type { ChatbotQuery, ChatbotResponse } from '@/types';
import { API_BASE, apiRequest } from './request';

interface McpTool {
  name: string;
  description: string;
  inputSchema?: Record<string, unknown>;
}

export const aiApi = {
  // Send query to chatbot
  queryChatbot: async (query: ChatbotQuery): Promise<ChatbotResponse> => {
    const response = await apiRequest<any>(`${API_BASE}/chatbot/query`, {
      method: 'POST',
      body: JSON.stringify({
        query: query.query,
        conversation_id: query.conversation_id,
        provider_override: query.provider_override,
        model_override: query.model_override,
        current_folder: query.current_folder,
        account_id: query.account_id,
        enabled_tools: query.enabled_tools,
      }),
    });

    return {
      text: response.text,
      conversationId: response.conversation_id,
      emailData: response.email_data,
      followupSuggestions: response.followup_suggestions || [],
      pendingActions: response.pending_actions || [],
    };
  },

  // AI Provider Management
  getAiProviders: async (): Promise<{
    currentProvider: string | null;
    availableProviders: Array<{
      name: string;
      provider_type: string;
      model: string;
      priority: number;
      enabled: boolean;
    }>;
  }> => {
    const response = await apiRequest<any>(`${API_BASE}/ai/providers`);
    return {
      currentProvider: response.current_provider,
      availableProviders: response.available_providers,
    };
  },

  setAiProvider: async (providerName: string): Promise<{ message: string; current_provider: string }> => {
    return await apiRequest<any>(`${API_BASE}/ai/providers/set`, {
      method: 'POST',
      body: JSON.stringify({
        provider_name: providerName,
      }),
    });
  },

  // AI Model Management
  getAiModels: async (): Promise<{
    currentModel: string | null;
    availableModels: string[];
    provider: string | null;
  }> => {
    const response = await apiRequest<any>(`${API_BASE}/ai/models`);
    // Transform snake_case from backend to camelCase for frontend
    return {
      currentModel: response.current_model,
      availableModels: response.available_models,
      provider: response.provider,
    };
  },

  setAiModel: async (modelName: string): Promise<{ message: string }> => {
    return await apiRequest<any>(`${API_BASE}/ai/models/set`, {
      method: 'POST',
      body: JSON.stringify({
        model_name: modelName,
      }),
    });
  },

  // MCP Tools
  getMcpTools: async (variant: 'low-level' | 'high-level'): Promise<{ tools: McpTool[] }> => {
    return await apiRequest<{ tools: McpTool[] }>(`${API_BASE}/mcp/tools?variant=${variant}`);
  },

  // AI Model Configurations (for tool-calling and drafting models)
  getModelConfigs: async (): Promise<{
    configs: Array<{
      role: string;
      provider: string;
      model_name: string;
      base_url: string | null;
      api_key: string | null;
      additional_config: string | null;
    }>;
  }> => {
    return await apiRequest<any>(`${API_BASE}/ai/model-configs`);
  },

  setModelConfig: async (config: {
    role: string;
    provider: string;
    model_name: string;
    base_url?: string;
    api_key?: string;
  }): Promise<{ message: string }> => {
    return await apiRequest<any>(`${API_BASE}/ai/model-configs`, {
      method: 'POST',
      body: JSON.stringify(config),
    });
  },

  getModelsForProvider: async (provider: string): Promise<{
    provider: string;
    available_models: string[];
  }> => {
    return await apiRequest<any>(`${API_BASE}/ai/models-for-provider?provider=${provider}`);
  },
};
