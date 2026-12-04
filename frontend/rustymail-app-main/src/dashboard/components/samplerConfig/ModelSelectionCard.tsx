// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Choosing the provider and model whose sampler settings are edited.

import React from 'react';
import { Loader2 } from 'lucide-react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { useModelsForProvider } from '../../api/hooks';
import { ALL_SUPPORTED_PROVIDERS } from './formState';

interface ModelSelectionCardProps {
  selectedProvider: string;
  handleProviderChange: (value: string) => void;
  configuredProviders: Set<string>;
  selectedModel: string;
  handleModelChange: (value: string) => void;
  isLoadingModels: boolean;
  modelsData: ReturnType<typeof useModelsForProvider>['data'];
}

export const ModelSelectionCard: React.FC<ModelSelectionCardProps> = ({
  selectedProvider,
  handleProviderChange,
  configuredProviders,
  selectedModel,
  handleModelChange,
  isLoadingModels,
  modelsData,
}) => {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Select Model</CardTitle>
        <CardDescription>
          Choose a provider and model to configure sampler settings
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid gap-4 md:grid-cols-2">
          {/* Provider Selection */}
          <div className="space-y-2">
            <Label htmlFor="provider">AI Provider</Label>
            <Select value={selectedProvider} onValueChange={handleProviderChange}>
              <SelectTrigger id="provider">
                <SelectValue placeholder="Select a provider" />
              </SelectTrigger>
              <SelectContent>
                {ALL_SUPPORTED_PROVIDERS.map((provider) => (
                  <SelectItem key={provider.name} value={provider.name}>
                    <span className="flex items-center gap-2">
                      {provider.label}
                      {configuredProviders.has(provider.name) && (
                        <span className="text-xs text-green-500">(active)</span>
                      )}
                    </span>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>

          {/* Model Selection */}
          <div className="space-y-2">
            <Label htmlFor="model">Model</Label>
            {isLoadingModels ? (
              <div className="flex items-center gap-2 h-10 px-3 border rounded-md bg-muted">
                <Loader2 className="h-4 w-4 animate-spin" />
                <span className="text-sm text-muted-foreground">Loading models...</span>
              </div>
            ) : !selectedProvider ? (
              <div className="h-10 px-3 border rounded-md bg-muted flex items-center">
                <span className="text-sm text-muted-foreground">Select a provider first</span>
              </div>
            ) : modelsData?.available_models && modelsData.available_models.length > 0 ? (
              <Select value={selectedModel} onValueChange={handleModelChange}>
                <SelectTrigger id="model">
                  <SelectValue placeholder="Select a model" />
                </SelectTrigger>
                <SelectContent>
                  {modelsData.available_models.map((model) => (
                    <SelectItem key={model} value={model}>
                      <div className="truncate max-w-[250px]" title={model}>
                        {model}
                      </div>
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            ) : (
              <Input
                id="model"
                placeholder="Enter model name (e.g., gpt-4o, claude-sonnet-4-5)"
                value={selectedModel}
                onChange={(e) => handleModelChange(e.target.value)}
              />
            )}
          </div>
        </div>
      </CardContent>
    </Card>
  );
};
