// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState, useCallback } from 'react';
import { Sliders } from 'lucide-react';
import { isServerManaged, ServerManagedSettings } from './ServerManagedSettings';
import {
  useSamplerConfig,
  useSamplerConfigs,
  useSetSamplerConfig,
  useDeleteSamplerConfig,
  useSamplerDefaults,
  useSamplerPresets,
  useImportSamplerPresets,
  useAiProviders,
  useModelsForProvider,
} from '../api/hooks';
import { PROVIDER_FIELDS, DEFAULT_FORM_STATE, type FormState } from './samplerConfig/formState';
import { PresetImportDialog } from './samplerConfig/PresetImportDialog';
import { ModelSelectionCard } from './samplerConfig/ModelSelectionCard';
import { SamplerSettingsCard } from './samplerConfig/SamplerSettingsCard';
import { SavedConfigsCard } from './samplerConfig/SavedConfigsCard';

const SamplerConfigPanel: React.FC = () => {
  const [selectedProvider, setSelectedProvider] = useState<string>('');
  const [selectedModel, setSelectedModel] = useState<string>('');
  const [formState, setFormState] = useState<FormState>(DEFAULT_FORM_STATE);
  const [hasChanges, setHasChanges] = useState(false);
  const [presetDialogOpen, setPresetDialogOpen] = useState(false);
  const [selectedPresets, setSelectedPresets] = useState<Set<string>>(new Set());
  const [overwriteExisting, setOverwriteExisting] = useState(false);

  // API hooks - providersData used to check which providers are configured
  const { data: providersData } = useAiProviders();
  const { data: modelsData, isLoading: isLoadingModels } = useModelsForProvider(selectedProvider || null);
  const { data: samplerConfig, isLoading: isLoadingConfig } = useSamplerConfig(
    selectedProvider || null,
    selectedModel || null
  );
  const { data: existingConfigs } = useSamplerConfigs();
  const { data: defaultsData } = useSamplerDefaults();
  const { data: presetsData } = useSamplerPresets();
  const setSamplerConfigMutation = useSetSamplerConfig();
  const deleteSamplerConfigMutation = useDeleteSamplerConfig();
  const importPresetsMutation = useImportSamplerPresets();

  // Get visible fields for current provider
  const visibleFields = PROVIDER_FIELDS[selectedProvider] || PROVIDER_FIELDS.default;

  // Load config when provider/model changes: the form is reloaded whenever
  // one of the values it was loaded from changes (adjusted during render, as
  // React recommends, instead of in an effect).
  const formSources = [samplerConfig, defaultsData, selectedProvider, selectedModel] as const;
  const [formLoadedFrom, setFormLoadedFrom] = useState<readonly unknown[] | null>(null);
  if (formLoadedFrom === null || formSources.some((value, i) => value !== formLoadedFrom[i])) {
    setFormLoadedFrom(formSources);
    if (samplerConfig) {
      setFormState({
        temperature: samplerConfig.temperature ?? DEFAULT_FORM_STATE.temperature,
        topP: samplerConfig.top_p ?? DEFAULT_FORM_STATE.topP,
        topK: samplerConfig.top_k ?? undefined,
        minP: samplerConfig.min_p ?? DEFAULT_FORM_STATE.minP,
        typicalP: samplerConfig.typical_p ?? undefined,
        repeatPenalty: samplerConfig.repeat_penalty ?? DEFAULT_FORM_STATE.repeatPenalty,
        numCtx: samplerConfig.num_ctx ?? DEFAULT_FORM_STATE.numCtx,
        maxTokens: samplerConfig.max_tokens ?? undefined,
        thinkMode: samplerConfig.think_mode ?? false,
        stopSequences: (samplerConfig.stop_sequences || []).join('\n'),
        systemPrompt: samplerConfig.system_prompt ?? '',
        description: samplerConfig.description ?? '',
      });
      setHasChanges(false);
    } else if (defaultsData && selectedProvider && selectedModel) {
      // Load environment defaults for new configs
      setFormState({
        temperature: defaultsData.temperature ?? DEFAULT_FORM_STATE.temperature,
        topP: defaultsData.top_p ?? DEFAULT_FORM_STATE.topP,
        topK: defaultsData.top_k ?? undefined,
        minP: defaultsData.min_p ?? DEFAULT_FORM_STATE.minP,
        typicalP: defaultsData.typical_p ?? undefined,
        repeatPenalty: defaultsData.repeat_penalty ?? DEFAULT_FORM_STATE.repeatPenalty,
        numCtx: defaultsData.num_ctx ?? DEFAULT_FORM_STATE.numCtx,
        maxTokens: defaultsData.max_tokens ?? undefined,
        thinkMode: defaultsData.think_mode ?? false,
        stopSequences: '',
        systemPrompt: '',
        description: '',
      });
      setHasChanges(false);
    }
  }

  const updateFormField = useCallback(<K extends keyof FormState>(field: K, value: FormState[K]) => {
    setFormState(prev => ({ ...prev, [field]: value }));
    setHasChanges(true);
  }, []);

  const handleProviderChange = (value: string) => {
    setSelectedProvider(value);
    setSelectedModel('');
    setHasChanges(false);
  };

  const handleModelChange = (value: string) => {
    setSelectedModel(value);
    setHasChanges(false);
  };

  const handleSave = async () => {
    if (!selectedProvider || !selectedModel) return;

    await setSamplerConfigMutation.mutateAsync({
      provider: selectedProvider,
      model_name: selectedModel,
      temperature: formState.temperature,
      top_p: formState.topP,
      top_k: formState.topK,
      min_p: formState.minP,
      typical_p: formState.typicalP,
      repeat_penalty: formState.repeatPenalty,
      num_ctx: formState.numCtx,
      max_tokens: formState.maxTokens,
      think_mode: formState.thinkMode,
      stop_sequences: formState.stopSequences.split('\n').filter(s => s.trim()),
      system_prompt: formState.systemPrompt || undefined,
      description: formState.description || undefined,
    });

    setHasChanges(false);
  };

  const handleReset = () => {
    if (defaultsData) {
      setFormState({
        temperature: defaultsData.temperature ?? DEFAULT_FORM_STATE.temperature,
        topP: defaultsData.top_p ?? DEFAULT_FORM_STATE.topP,
        topK: defaultsData.top_k ?? undefined,
        minP: defaultsData.min_p ?? DEFAULT_FORM_STATE.minP,
        typicalP: defaultsData.typical_p ?? undefined,
        repeatPenalty: defaultsData.repeat_penalty ?? DEFAULT_FORM_STATE.repeatPenalty,
        numCtx: defaultsData.num_ctx ?? DEFAULT_FORM_STATE.numCtx,
        maxTokens: defaultsData.max_tokens ?? undefined,
        thinkMode: defaultsData.think_mode ?? false,
        stopSequences: '',
        systemPrompt: '',
        description: '',
      });
      setHasChanges(true);
    }
  };

  const handleDelete = async () => {
    if (!selectedProvider || !selectedModel) return;

    if (window.confirm(`Delete sampler config for ${selectedProvider}/${selectedModel}?`)) {
      await deleteSamplerConfigMutation.mutateAsync({
        provider: selectedProvider,
        modelName: selectedModel,
      });
      setSelectedModel('');
      setHasChanges(false);
    }
  };

  // Check which providers are currently configured (for showing status indicators)
  const configuredProviders = new Set(providersData?.availableProviders?.map(p => p.name) || []);

  // Check if current model has a saved config
  const hasSavedConfig = existingConfigs?.configs?.some(
    c => c.provider === selectedProvider && c.model_name === selectedModel
  );

  // Preset selection helpers
  const togglePreset = (provider: string, modelName: string) => {
    const key = `${provider}/${modelName}`;
    setSelectedPresets(prev => {
      const next = new Set(prev);
      if (next.has(key)) {
        next.delete(key);
      } else {
        next.add(key);
      }
      return next;
    });
  };

  const selectAllPresets = () => {
    if (!presetsData?.categories) return;
    const allKeys = presetsData.categories.flatMap(cat =>
      cat.presets.map(p => `${p.provider}/${p.model_name}`)
    );
    setSelectedPresets(new Set(allKeys));
  };

  const deselectAllPresets = () => {
    setSelectedPresets(new Set());
  };

  const handleImportPresets = async () => {
    if (selectedPresets.size === 0) return;

    const presetsToImport = Array.from(selectedPresets).map(key => {
      const [provider, ...modelParts] = key.split('/');
      return { provider, model_name: modelParts.join('/') };
    });

    await importPresetsMutation.mutateAsync({
      presets: presetsToImport,
      overwrite: overwriteExisting,
    });

    setPresetDialogOpen(false);
    setSelectedPresets(new Set());
  };

  return (
    <div className="h-full overflow-auto p-6">
      <div className="max-w-4xl mx-auto space-y-6">
        <div className="flex items-center justify-between mb-6">
          <div className="flex items-center gap-3">
            <Sliders className="h-6 w-6 text-primary" />
            <div>
              <h2 className="text-2xl font-bold">Sampler Configuration</h2>
              <p className="text-muted-foreground">
                Configure AI model sampler settings for local LLM inference
              </p>
            </div>
          </div>

          {/* Import Presets Button */}
          <PresetImportDialog presetDialogOpen={presetDialogOpen} setPresetDialogOpen={setPresetDialogOpen} presetsData={presetsData} selectedPresets={selectedPresets} togglePreset={togglePreset} selectAllPresets={selectAllPresets} deselectAllPresets={deselectAllPresets} overwriteExisting={overwriteExisting} setOverwriteExisting={setOverwriteExisting} handleImportPresets={handleImportPresets} importPresetsMutation={importPresetsMutation} />
        </div>

        <ModelSelectionCard selectedProvider={selectedProvider} handleProviderChange={handleProviderChange} configuredProviders={configuredProviders} selectedModel={selectedModel} handleModelChange={handleModelChange} isLoadingModels={isLoadingModels} modelsData={modelsData} />

        {isServerManaged(selectedProvider) ? (
          <ServerManagedSettings provider={selectedProvider} />
        ) : selectedProvider && selectedModel && (
          <SamplerSettingsCard selectedProvider={selectedProvider} selectedModel={selectedModel} hasSavedConfig={hasSavedConfig} isLoadingConfig={isLoadingConfig} visibleFields={visibleFields} formState={formState} updateFormField={updateFormField} handleSave={handleSave} handleReset={handleReset} handleDelete={handleDelete} hasChanges={hasChanges} setSamplerConfigMutation={setSamplerConfigMutation} deleteSamplerConfigMutation={deleteSamplerConfigMutation} />
        )}

        {/* List of existing configs */}
        {existingConfigs?.configs && existingConfigs.configs.length > 0 && (
          <SavedConfigsCard existingConfigs={existingConfigs} selectedProvider={selectedProvider} selectedModel={selectedModel} setSelectedProvider={setSelectedProvider} setSelectedModel={setSelectedModel} />
        )}
      </div>
    </div>
  );
};

export default SamplerConfigPanel;
