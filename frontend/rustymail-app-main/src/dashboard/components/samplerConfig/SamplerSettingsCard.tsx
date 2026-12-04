// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The sampler fields for the chosen provider and model, with save, reset and delete.

import React from 'react';
import { Save, Loader2, RotateCcw, Trash2 } from 'lucide-react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Slider } from '@/components/ui/slider';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import type { useSetSamplerConfig, useDeleteSamplerConfig } from '../../api/hooks';
import type { FormState } from './formState';
import { FieldTooltip } from './FieldTooltip';

interface SamplerSettingsCardProps {
  selectedProvider: string;
  selectedModel: string;
  hasSavedConfig: boolean;
  isLoadingConfig: boolean;
  visibleFields: string[];
  formState: FormState;
  updateFormField: <K extends keyof FormState>(field: K, value: FormState[K]) => void;
  handleSave: () => Promise<void>;
  handleReset: () => void;
  handleDelete: () => Promise<void>;
  hasChanges: boolean;
  setSamplerConfigMutation: ReturnType<typeof useSetSamplerConfig>;
  deleteSamplerConfigMutation: ReturnType<typeof useDeleteSamplerConfig>;
}

export const SamplerSettingsCard: React.FC<SamplerSettingsCardProps> = ({
  selectedProvider,
  selectedModel,
  hasSavedConfig,
  isLoadingConfig,
  visibleFields,
  formState,
  updateFormField,
  handleSave,
  handleReset,
  handleDelete,
  hasChanges,
  setSamplerConfigMutation,
  deleteSamplerConfigMutation,
}) => {
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          Sampler Settings
          {isLoadingConfig && <Loader2 className="h-4 w-4 animate-spin" />}
          {hasSavedConfig && (
            <span className="text-xs bg-green-100 dark:bg-green-900 text-green-700 dark:text-green-300 px-2 py-0.5 rounded">
              Saved
            </span>
          )}
        </CardTitle>
        <CardDescription>
          Configure sampling parameters for {selectedProvider}/{selectedModel}
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-6">
        {/* Temperature */}
        {visibleFields.includes('temperature') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Temperature: {formState.temperature.toFixed(2)}</Label>
              <FieldTooltip text="Controls randomness. 0 = deterministic, 2 = very random. Lower values make output more focused." />
            </div>
            <Slider
              value={[formState.temperature]}
              onValueChange={([v]) => updateFormField('temperature', v)}
              min={0}
              max={2}
              step={0.05}
            />
          </div>
        )}

        {/* Top P */}
        {visibleFields.includes('topP') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Top P: {formState.topP.toFixed(2)}</Label>
              <FieldTooltip text="Nucleus sampling. Only consider tokens with cumulative probability up to this value. 1.0 = disabled." />
            </div>
            <Slider
              value={[formState.topP]}
              onValueChange={([v]) => updateFormField('topP', v)}
              min={0}
              max={1}
              step={0.01}
            />
          </div>
        )}

        {/* Top K */}
        {visibleFields.includes('topK') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Top K (optional)</Label>
              <FieldTooltip text="Only consider the top K most likely tokens. Leave empty to disable." />
            </div>
            <Input
              type="number"
              placeholder="Empty = disabled"
              value={formState.topK ?? ''}
              onChange={(e) => updateFormField('topK', e.target.value ? parseInt(e.target.value) : undefined)}
              min={1}
              max={100}
            />
          </div>
        )}

        {/* Min P */}
        {visibleFields.includes('minP') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Min P: {formState.minP.toFixed(3)}</Label>
              <FieldTooltip text="Minimum probability threshold. Tokens below this probability are filtered out. Recommended: 0.01" />
            </div>
            <Slider
              value={[formState.minP]}
              onValueChange={([v]) => updateFormField('minP', v)}
              min={0}
              max={0.5}
              step={0.005}
            />
          </div>
        )}

        {/* Typical P (top-n-sigma) */}
        {visibleFields.includes('typicalP') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Typical P (top-nσ): {formState.typicalP?.toFixed(2) ?? 'disabled'}</Label>
              <FieldTooltip text="Tail-free sampling. Filters low probability tokens based on second derivative of distribution. 1.0 = disabled. Try 0.95 for more focused output." />
            </div>
            <div className="flex items-center gap-2">
              <Slider
                value={[formState.typicalP ?? 1.0]}
                onValueChange={([v]) => updateFormField('typicalP', v === 1.0 ? undefined : v)}
                min={0.5}
                max={1}
                step={0.01}
                className="flex-1"
              />
              <button
                type="button"
                onClick={() => updateFormField('typicalP', undefined)}
                className="text-xs text-muted-foreground hover:text-foreground"
              >
                Clear
              </button>
            </div>
          </div>
        )}

        {/* Repeat Penalty */}
        {visibleFields.includes('repeatPenalty') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Repeat Penalty: {formState.repeatPenalty.toFixed(2)}</Label>
              <FieldTooltip text="Penalizes repetition. 1.0 = disabled. Higher values reduce repetition." />
            </div>
            <Slider
              value={[formState.repeatPenalty]}
              onValueChange={([v]) => updateFormField('repeatPenalty', v)}
              min={0}
              max={2}
              step={0.05}
            />
          </div>
        )}

        {/* Context Window */}
        {visibleFields.includes('numCtx') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Context Window (num_ctx)</Label>
              <FieldTooltip text="Maximum context size in tokens. Larger = more memory but better understanding. Default: 8192" />
            </div>
            <Input
              type="number"
              value={formState.numCtx}
              onChange={(e) => updateFormField('numCtx', parseInt(e.target.value) || 2048)}
              min={512}
              max={200000}
              step={1024}
            />
            <p className="text-xs text-muted-foreground">
              Common values: 8192, 32768, 51200, 131072, 200000
            </p>
          </div>
        )}

        {/* Max Tokens */}
        {visibleFields.includes('maxTokens') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Max Tokens (optional)</Label>
              <FieldTooltip text="Maximum tokens to generate. Leave empty for no limit." />
            </div>
            <Input
              type="number"
              placeholder="Empty = no limit"
              value={formState.maxTokens ?? ''}
              onChange={(e) => updateFormField('maxTokens', e.target.value ? parseInt(e.target.value) : undefined)}
              min={1}
              max={100000}
            />
          </div>
        )}

        {/* Think Mode */}
        {visibleFields.includes('thinkMode') && (
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Label htmlFor="think-mode">Think Mode</Label>
              <FieldTooltip text="Enable verbose reasoning output. Disable for cleaner tool-calling responses (recommended for GLM-4, Qwen)." />
            </div>
            <Switch
              id="think-mode"
              checked={formState.thinkMode}
              onCheckedChange={(checked) => updateFormField('thinkMode', checked)}
            />
          </div>
        )}

        {/* Stop Sequences */}
        {visibleFields.includes('stopSequences') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>Stop Sequences (one per line)</Label>
              <FieldTooltip text="Text sequences that stop generation when encountered." />
            </div>
            <Textarea
              placeholder="Enter stop sequences, one per line"
              value={formState.stopSequences}
              onChange={(e) => updateFormField('stopSequences', e.target.value)}
              rows={3}
            />
          </div>
        )}

        {/* System Prompt */}
        {visibleFields.includes('systemPrompt') && (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <Label>System Prompt (optional)</Label>
              <FieldTooltip text="Custom system prompt for this model. Overrides the default RustyMail assistant prompt. Leave empty to use the default." />
            </div>
            <Textarea
              placeholder="You are RustyMail Assistant, an email management AI..."
              value={formState.systemPrompt}
              onChange={(e) => updateFormField('systemPrompt', e.target.value)}
              rows={4}
              className="font-mono text-sm"
            />
            <p className="text-xs text-muted-foreground">
              Leave empty to use the default system prompt. The prompt defines the AI's behavior and capabilities.
            </p>
          </div>
        )}

        {/* Description */}
        <div className="space-y-2">
          <Label>Description (optional)</Label>
          <Input
            placeholder="Notes about this configuration"
            value={formState.description}
            onChange={(e) => updateFormField('description', e.target.value)}
          />
        </div>

        {/* Action Buttons */}
        <div className="flex gap-3 pt-4">
          <Button
            onClick={handleSave}
            disabled={!hasChanges || setSamplerConfigMutation.isPending}
            className="flex-1"
          >
            {setSamplerConfigMutation.isPending ? (
              <>
                <Loader2 className="h-4 w-4 mr-2 animate-spin" />
                Saving...
              </>
            ) : (
              <>
                <Save className="h-4 w-4 mr-2" />
                Save Configuration
              </>
            )}
          </Button>
          <Button variant="outline" onClick={handleReset}>
            <RotateCcw className="h-4 w-4 mr-2" />
            Reset to Defaults
          </Button>
          {hasSavedConfig && (
            <Button
              variant="destructive"
              onClick={handleDelete}
              disabled={deleteSamplerConfigMutation.isPending}
            >
              {deleteSamplerConfigMutation.isPending ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Trash2 className="h-4 w-4" />
              )}
            </Button>
          )}
        </div>

        {hasChanges && (
          <p className="text-xs text-amber-600 dark:text-amber-400">
            You have unsaved changes
          </p>
        )}
      </CardContent>
    </Card>
  );
};
