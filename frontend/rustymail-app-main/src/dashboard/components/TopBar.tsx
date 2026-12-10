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
import { Button } from '@/components/ui/button';
import { useConfig, useSetActiveAdapter, useAiProviders, useSetAiProvider, useAiModels, useSetAiModel } from '@/dashboard/api/hooks';
import { Loader2, Bot, Search, Sun, Moon, Monitor, X, LogOut } from 'lucide-react';
import { logOut } from '@/dashboard/api/session';
import { config as dashboardConfig } from '@/dashboard/config';
import { useTheme } from '@/contexts/ThemeContext';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { AccountSelector } from './AccountSelector';
import { showsMailControls } from './accountPresence';
import { useAccount } from '@/contexts/AccountContext';
import { modelsMatching } from '../utils/modelsMatching';

interface TopBarProps {
  onAddAccount?: () => void;
}

const TopBar: React.FC<TopBarProps> = ({ onAddAccount }) => {
  const { theme, setTheme } = useTheme();
  const { accounts, loading: isAccountsLoading } = useAccount();
  const mailControlsShown = showsMailControls(isAccountsLoading, accounts.length);
  const { data: config, isLoading: isConfigLoading, error: configError } = useConfig();
  const setActiveAdapterMutation = useSetActiveAdapter();

  // AI Provider hooks
  const { data: aiProviders, isLoading: isAiProvidersLoading } = useAiProviders();
  const setAiProviderMutation = useSetAiProvider();

  // AI Model hooks
  const { data: aiModels, isLoading: isAiModelsLoading } = useAiModels();
  const setAiModelMutation = useSetAiModel();

  // Local state for model search
  const [modelSearchQuery, setModelSearchQuery] = useState('');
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
    () => modelsMatching(availableModels, modelSearchQuery),
    [availableModels, modelSearchQuery]
  );

  // Restore saved model when provider changes
  useEffect(() => {
    if (aiProviders?.currentProvider && aiModels?.availableModels && aiModels.availableModels.length > 0) {
      const savedModel = localStorage.getItem(`selectedModel_${aiProviders.currentProvider}`);
      if (savedModel && aiModels.availableModels.includes(savedModel)) {
        // Only set if it's different from current to avoid unnecessary API calls
        if (aiModels.currentModel !== savedModel) {
          setAiModelMutation.mutate(savedModel);
        }
      }
    }
  }, [aiProviders?.currentProvider, aiModels?.availableModels]);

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
    setModelSearchQuery(query);
    const matches = modelsMatching(availableModels, query);
    if (query.trim() && matches.length === 1 && matches[0] !== aiModels?.currentModel) {
      handleAiModelChange(matches[0]);
    }
  };

  return (
    <header 
      className="w-full bg-white/70 dark:bg-black/30 backdrop-blur-lg border-b border-border sticky top-0 z-10 shadow-sm"
      data-testid="top-bar"
    >
      <div className="container mx-auto px-4 py-3 flex items-center justify-between gap-4">
        <div className="flex items-center">
          <div className="font-semibold text-xl text-foreground whitespace-nowrap">
            {dashboardConfig.dashboard.title}
          </div>
        </div>
        
        {/* One line at any width: labels drop out on a narrow window, nothing wraps. */}
        <div className="flex items-center space-x-3 min-w-0">
          <AccountSelector onAddAccount={onAddAccount} />

          {mailControlsShown && (<>
          <div className="flex items-center space-x-2">
            <span className="hidden xl:inline whitespace-nowrap text-sm text-muted-foreground">IMAP Adapter:</span>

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
            <span className="hidden xl:inline whitespace-nowrap text-sm text-muted-foreground">AI Provider:</span>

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

          <div className="flex items-center space-x-2">
            <span className="hidden xl:inline whitespace-nowrap text-sm text-muted-foreground">Model:</span>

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
                      setModelSearchQuery(''); // Clear search when closing
                    }
                  }}
                  disabled={setAiModelMutation.isPending || !aiProviders?.currentProvider}
                  data-testid="ai-model-selector"
                >
                  <SelectTrigger className="w-[160px] 2xl:w-[280px] h-8" aria-label="AI model" title="AI model">
                    <SelectValue placeholder="Select model" />
                  </SelectTrigger>
                  <SelectContent>
                    <div className="p-2 border-b" onPointerDown={(e) => e.stopPropagation()}>
                      <div className="relative">
                        <Search className="absolute left-2 top-2.5 h-4 w-4 text-muted-foreground pointer-events-none" />
                        <Input
                          ref={searchInputRef}
                          placeholder="Search models..."
                          value={modelSearchQuery}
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
                        {modelSearchQuery && (
                          <button
                            type="button"
                            onClick={(e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              setModelSearchQuery('');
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


          {aiProviders?.currentProvider && (
            <div className="hidden 2xl:flex whitespace-nowrap text-xs text-muted-foreground">
              <span className="px-2 py-1 rounded-md bg-secondary/20">
                {aiProviders.currentProvider.charAt(0).toUpperCase() + aiProviders.currentProvider.slice(1)} AI
              </span>
            </div>
          )}
          </>)}

          <Button
            variant="ghost"
            size="icon"
            className="h-8 w-8"
            title="Sign out"
            onClick={async () => {
              await logOut();
              window.location.reload();
            }}
          >
            <LogOut className="h-4 w-4" />
            <span className="sr-only">Sign out</span>
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="h-8 w-8">
                <Sun className="h-4 w-4 rotate-0 scale-100 transition-all dark:-rotate-90 dark:scale-0" />
                <Moon className="absolute h-4 w-4 rotate-90 scale-0 transition-all dark:rotate-0 dark:scale-100" />
                <span className="sr-only">Toggle theme</span>
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onClick={() => setTheme('light')}>
                <Sun className="mr-2 h-4 w-4" />
                <span>Light</span>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => setTheme('dark')}>
                <Moon className="mr-2 h-4 w-4" />
                <span>Dark</span>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => setTheme('system')}>
                <Monitor className="mr-2 h-4 w-4" />
                <span>System</span>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
    </header>
  );
};

export default TopBar;
