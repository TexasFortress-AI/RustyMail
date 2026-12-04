// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Sampler form state, its defaults, and which fields each provider supports.

// All supported providers (shown in dropdown regardless of configuration status)
export const ALL_SUPPORTED_PROVIDERS = [
  { name: 'ollama', label: 'Ollama' },
  { name: 'llamacpp', label: 'llama.cpp' },
  { name: 'lmstudio', label: 'LM Studio' },
  { name: 'model_serve', label: 'model_serve' },
  { name: 'openai', label: 'OpenAI' },
  { name: 'anthropic', label: 'Anthropic' },
  { name: 'openrouter', label: 'OpenRouter' },
  { name: 'deepseek', label: 'DeepSeek' },
  { name: 'xai', label: 'xAI (Grok)' },
  { name: 'gemini', label: 'Google Gemini' },
  { name: 'mistral', label: 'Mistral AI' },
  { name: 'morpheus', label: 'Morpheus' },
];

// Provider-specific field visibility
export const PROVIDER_FIELDS: Record<string, string[]> = {
  ollama: ['temperature', 'topP', 'topK', 'minP', 'typicalP', 'repeatPenalty', 'numCtx', 'thinkMode', 'stopSequences', 'systemPrompt'],
  llamacpp: ['temperature', 'topP', 'topK', 'minP', 'typicalP', 'repeatPenalty', 'numCtx', 'thinkMode', 'stopSequences', 'systemPrompt'],
  lmstudio: ['temperature', 'topP', 'topK', 'minP', 'typicalP', 'repeatPenalty', 'numCtx', 'maxTokens', 'stopSequences', 'systemPrompt'],
  openai: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  anthropic: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  openrouter: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  deepseek: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  xai: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  gemini: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  mistral: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  morpheus: ['temperature', 'topP', 'maxTokens', 'stopSequences', 'systemPrompt'],
  default: ['temperature', 'topP', 'topK', 'minP', 'typicalP', 'repeatPenalty', 'numCtx', 'maxTokens', 'thinkMode', 'stopSequences', 'systemPrompt'],
};

export interface FormState {
  temperature: number;
  topP: number;
  topK: number | undefined;
  minP: number;
  typicalP: number | undefined;
  repeatPenalty: number;
  numCtx: number;
  maxTokens: number | undefined;
  thinkMode: boolean;
  stopSequences: string;
  systemPrompt: string;
  description: string;
}

export const DEFAULT_FORM_STATE: FormState = {
  temperature: 0.7,
  topP: 1.0,
  topK: undefined,
  minP: 0.01,
  typicalP: undefined,
  repeatPenalty: 1.0,
  numCtx: 8192,
  maxTokens: undefined,
  thinkMode: false,
  stopSequences: '',
  systemPrompt: '',
  description: '',
};
