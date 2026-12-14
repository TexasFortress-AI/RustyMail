// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState, useMemo, useEffect, useRef } from 'react';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from '@/components/ui/select';
import { Input } from '@/components/ui/input';
import { useAiProviders, useAiModels, useSetAiModel } from '@/dashboard/api/hooks';
import { Loader2, Search, X } from 'lucide-react';
import { modelsMatching } from '../utils/modelsMatching';

interface AiModelPickerProps {
  labelClassName: string;
  triggerClassName: string;
  searchQuery: string;
  onSearchQueryChange: (query: string) => void;
}

// The "Model" picker with its search box, for the current AI provider.
const AiModelPicker: React.FC<AiModelPickerProps> = ({
  labelClassName,
  triggerClassName,
  searchQuery,
  onSearchQueryChange,
}) => {
  const { data: aiProviders } = useAiProviders();
  const { data: aiModels, isLoading: isAiModelsLoading } = useAiModels();
  const setAiModelMutation = useSetAiModel();

  const [isModelSelectOpen, setIsModelSelectOpen] = useState(false);
  const searchInputRef = useRef<HTMLInputElement>(null);

  // Focus search input when dropdown opens
  useEffect(() => {
    if (isModelSelectOpen && searchInputRef.current) {
      // Use setTimeout to ensure the Select has finished rendering
      setTimeout(() => {
        searchInputRef.current?.focus();
      }, 0);
    }
  }, [isModelSelectOpen]);

  // Filter models based on search query
  const availableModels = aiModels?.availableModels;
  const filteredModels = useMemo(
    () => modelsMatching(availableModels, searchQuery),
    [availableModels, searchQuery]
  );

  // Handle AI model selection
  const handleAiModelChange = (value: string) => {
    setAiModelMutation.mutate(value);

    // Store the model selection for this provider
    if (aiProviders?.currentProvider) {
      localStorage.setItem(`selectedModel_${aiProviders.currentProvider}`, value);
    }
  };

  // Typing a search that leaves exactly one model selects it at once.
  const handleModelSearchChange = (query: string) => {
    onSearchQueryChange(query);
    const matches = modelsMatching(availableModels, query);
    if (query.trim() && matches.length === 1 && matches[0] !== aiModels?.currentModel) {
      handleAiModelChange(matches[0]);
    }
  };

  return (
    <div className="flex items-center space-x-2">
      <span className={labelClassName}>Model:</span>

      {isAiModelsLoading ? (
        <div className="flex items-center space-x-2">
          <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
          <span className="text-sm text-muted-foreground">Loading...</span>
        </div>
      ) : aiModels?.availableModels && aiModels.availableModels.length > 0 ? (
        <div className="relative">
          <Select
            value={aiModels.currentModel || ''}
            onValueChange={handleAiModelChange}
            onOpenChange={(open) => {
              setIsModelSelectOpen(open);
              if (!open) {
                onSearchQueryChange(''); // Clear search when closing
              }
            }}
            disabled={setAiModelMutation.isPending || !aiProviders?.currentProvider}
            data-testid="ai-model-selector"
          >
            <SelectTrigger className={triggerClassName} aria-label="AI model" title="AI model">
              <SelectValue placeholder="Select model" />
            </SelectTrigger>
            <SelectContent>
              <div className="p-2 border-b" onPointerDown={(e) => e.stopPropagation()}>
                <div className="relative">
                  <Search className="absolute left-2 top-2.5 h-4 w-4 text-muted-foreground pointer-events-none" />
                  <Input
                    ref={searchInputRef}
                    placeholder="Search models..."
                    value={searchQuery}
                    onChange={(e) => handleModelSearchChange(e.target.value)}
                    onKeyDown={(e) => {
                      // Prevent Select from closing when typing
                      e.stopPropagation();
                    }}
                    onMouseDown={(e) => {
                      // Prevent Select from stealing focus
                      e.stopPropagation();
                    }}
                    className="pl-8 pr-8 h-8"
                    autoFocus={true}
                  />
                  {searchQuery && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        onSearchQueryChange('');
                        // Maintain focus on the input
                        setTimeout(() => searchInputRef.current?.focus(), 0);
                      }}
                      onMouseDown={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                      }}
                      className="absolute right-2 top-2.5 h-4 w-4 text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
                    >
                      <X className="h-4 w-4" />
                    </button>
                  )}
                </div>
              </div>
              <div className="max-h-60 overflow-y-auto">
                {filteredModels.length > 0 ? (
                  filteredModels.map((model) => (
                    <SelectItem
                      key={model}
                      value={model}
                      className="cursor-pointer"
                    >
                      <div className="truncate max-w-[250px]" title={model}>
                        {model}
                      </div>
                    </SelectItem>
                  ))
                ) : (
                  <div className="p-2 text-sm text-muted-foreground text-center">
                    No models found
                  </div>
                )}
              </div>
            </SelectContent>
          </Select>
        </div>
      ) : !aiProviders?.currentProvider ? (
        <div className="px-2 py-1 h-8 flex items-center whitespace-nowrap rounded-md bg-muted text-sm text-muted-foreground">
          No provider
        </div>
      ) : (
        <div className="px-2 py-1 h-8 flex items-center whitespace-nowrap rounded-md bg-muted text-sm text-muted-foreground">
          No models available
        </div>
      )}
    </div>
  );
};

export default AiModelPicker;
