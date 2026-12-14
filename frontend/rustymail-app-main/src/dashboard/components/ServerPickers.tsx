// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState } from 'react';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from '@/components/ui/select';
import { useConfig, useSetActiveAdapter, useAiProviders, useSetAiProvider, useAiModels } from '@/dashboard/api/hooks';
import { Loader2, Bot } from 'lucide-react';
import AiModelPicker from './AiModelPicker';
import type { ServerPickersPlace } from './accountPresence';

// In the top bar the labels drop out on a narrow window so the bar stays on one
// line. In the Models tab there is room, so the labels always show.
const PLACE_STYLE: Record<ServerPickersPlace, { label: string; modelTrigger: string }> = {
  'top-bar': {
    label: 'hidden xl:inline whitespace-nowrap text-sm text-muted-foreground',
    modelTrigger: 'w-[160px] 2xl:w-[280px] h-8',
  },
  'models-tab': {
    label: 'whitespace-nowrap text-sm text-muted-foreground',
    modelTrigger: 'w-[240px] h-8',
  },
};

interface ServerPickersProps {
  place: ServerPickersPlace;
}

// The IMAP adapter, AI provider and model pickers. Rendered as a run of siblings so
// the place that shows them (top bar or Models tab) decides how they are laid out.
const ServerPickers: React.FC<ServerPickersProps> = ({ place }) => {
  const style = PLACE_STYLE[place];
  const { data: config, isLoading: isConfigLoading, error: configError } = useConfig();
  const setActiveAdapterMutation = useSetActiveAdapter();

  // AI Provider hooks
  const { data: aiProviders, isLoading: isAiProvidersLoading } = useAiProviders();
  const setAiProviderMutation = useSetAiProvider();

  // AI Model hooks
  const { data: aiModels } = useAiModels();

  // Local state for model search
  const [modelSearchQuery, setModelSearchQuery] = useState('');

  // Debug logging
  console.log('TopBar config data:', config);
  console.log('TopBar config loading:', isConfigLoading);
  console.log('TopBar config error:', configError);
  console.log('TopBar AI providers data:', aiProviders);
  console.log('TopBar AI models data:', aiModels);

  // Handle adapter selection
  const handleAdapterChange = (value: string) => {
    setActiveAdapterMutation.mutate(value);
  };

  // Handle AI provider selection
  const handleAiProviderChange = (value: string) => {
    // Store the current model selection before switching providers
    if (aiProviders?.currentProvider && aiModels?.currentModel) {
      localStorage.setItem(`selectedModel_${aiProviders.currentProvider}`, aiModels.currentModel);
    }

    setAiProviderMutation.mutate(value);

    // Clear model search when switching providers
    setModelSearchQuery('');
  };

  return (
    <>
      <div className="flex items-center space-x-2">
        <span className={style.label}>IMAP Adapter:</span>

        {isConfigLoading ? (
          <div className="flex items-center space-x-2">
            <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Loading...</span>
          </div>
        ) : configError ? (
          <div className="text-sm text-red-500">Error loading config</div>
        ) : config ? (
          <Select
            defaultValue={config.activeAdapter.id}
            onValueChange={handleAdapterChange}
            disabled={setActiveAdapterMutation.isPending}
            data-testid="imap-adapter-selector"
          >
            <SelectTrigger className="w-[140px] h-8" aria-label="IMAP adapter" title="IMAP adapter">
              <SelectValue placeholder="Select adapter" />
            </SelectTrigger>
            <SelectContent>
              {config.availableAdapters.map((adapter) => (
                <SelectItem
                  key={adapter.id}
                  value={adapter.id}
                  className="cursor-pointer"
                >
                  {adapter.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <div className="text-sm text-muted-foreground">No config available</div>
        )}
      </div>

      <div className="flex items-center space-x-2">
        <Bot className="h-4 w-4 text-muted-foreground" />
        <span className={style.label}>AI Provider:</span>

        {isAiProvidersLoading ? (
          <div className="flex items-center space-x-2">
            <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Loading...</span>
          </div>
        ) : (
          <Select
            value={aiProviders?.currentProvider || 'none'}
            onValueChange={handleAiProviderChange}
            disabled={setAiProviderMutation.isPending}
            data-testid="ai-provider-selector"
          >
            <SelectTrigger className="w-[120px] h-8" aria-label="AI provider" title="AI provider">
              <SelectValue placeholder="Select AI" />
            </SelectTrigger>
            <SelectContent>
              {aiProviders?.availableProviders.filter(provider => provider.enabled).map((provider) => (
                <SelectItem
                  key={provider.name}
                  value={provider.name}
                  className="cursor-pointer"
                >
                  {provider.name.charAt(0).toUpperCase() + provider.name.slice(1)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
      </div>

      <AiModelPicker
        labelClassName={style.label}
        triggerClassName={style.modelTrigger}
        searchQuery={modelSearchQuery}
        onSearchQueryChange={setModelSearchQuery}
      />

      {place === 'top-bar' && aiProviders?.currentProvider && (
        <div className="hidden 2xl:flex whitespace-nowrap text-xs text-muted-foreground">
          <span className="px-2 py-1 rounded-md bg-secondary/20">
            {aiProviders.currentProvider.charAt(0).toUpperCase() + aiProviders.currentProvider.slice(1)} AI
          </span>
        </div>
      )}
    </>
  );
};

export default ServerPickers;
