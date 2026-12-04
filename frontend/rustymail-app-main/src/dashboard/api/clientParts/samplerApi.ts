// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Dashboard API calls: sampler configurations and presets, and their types.

import { API_BASE, apiRequest } from './request';

// Sampler Configuration Types
export interface SamplerConfig {
  id?: number;
  provider: string;
  model_name: string;
  temperature?: number;
  top_p?: number;
  top_k?: number;
  min_p?: number;
  typical_p?: number;  // top-n-sigma / tail-free sampling
  repeat_penalty?: number;
  num_ctx?: number;
  max_tokens?: number;
  think_mode: boolean;
  stop_sequences: string[];
  system_prompt?: string;  // Custom system prompt override
  provider_options: Record<string, unknown>;
  description?: string;
  created_at?: string;
  updated_at?: string;
}

export interface SamplerConfigInput {
  provider: string;
  model_name: string;
  temperature?: number;
  top_p?: number;
  top_k?: number;
  min_p?: number;
  typical_p?: number;
  repeat_penalty?: number;
  num_ctx?: number;
  max_tokens?: number;
  think_mode?: boolean;
  stop_sequences?: string[];
  system_prompt?: string;
  provider_options?: Record<string, unknown>;
  description?: string;
}

// MCP Tool type
// Preset Category type
export interface PresetCategory {
  name: string;
  description: string;
  presets: SamplerConfig[];
}

export const samplerApi = {
  // Sampler Configuration Management
  getSamplerConfig: async (provider: string, modelName: string): Promise<SamplerConfig> => {
    return await apiRequest<SamplerConfig>(`${API_BASE}/ai/sampler-configs?provider=${encodeURIComponent(provider)}&model_name=${encodeURIComponent(modelName)}`);
  },

  listSamplerConfigs: async (): Promise<{ configs: SamplerConfig[] }> => {
    return await apiRequest<{ configs: SamplerConfig[] }>(`${API_BASE}/ai/sampler-configs/list`);
  },

  setSamplerConfig: async (config: SamplerConfigInput): Promise<{ message: string; config: SamplerConfig }> => {
    return await apiRequest<{ message: string; config: SamplerConfig }>(`${API_BASE}/ai/sampler-configs`, {
      method: 'POST',
      body: JSON.stringify(config),
    });
  },

  deleteSamplerConfig: async (provider: string, modelName: string): Promise<{ message: string }> => {
    return await apiRequest<{ message: string }>(`${API_BASE}/ai/sampler-configs?provider=${encodeURIComponent(provider)}&model_name=${encodeURIComponent(modelName)}`, {
      method: 'DELETE',
    });
  },

  getSamplerDefaults: async (): Promise<SamplerConfig> => {
    return await apiRequest<SamplerConfig>(`${API_BASE}/ai/sampler-configs/defaults`);
  },

  getSamplerPresets: async (): Promise<{ categories: PresetCategory[] }> => {
    return await apiRequest<{ categories: PresetCategory[] }>(`${API_BASE}/ai/sampler-configs/presets`);
  },

  importSamplerPresets: async (presets: { provider: string; model_name: string }[], overwrite: boolean = false): Promise<{ message: string; imported: number; skipped: number }> => {
    return await apiRequest<{ message: string; imported: number; skipped: number }>(`${API_BASE}/ai/sampler-configs/presets/import`, {
      method: 'POST',
      body: JSON.stringify({ presets, overwrite }),
    });
  },
};
