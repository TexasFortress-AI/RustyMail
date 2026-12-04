// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The dialog that imports recommended sampler presets.

import React from 'react';
import { Loader2, Download, Check } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import type { useSamplerPresets, useImportSamplerPresets } from '../../api/hooks';

interface PresetImportDialogProps {
  presetDialogOpen: boolean;
  setPresetDialogOpen: React.Dispatch<React.SetStateAction<boolean>>;
  presetsData: ReturnType<typeof useSamplerPresets>['data'];
  selectedPresets: Set<string>;
  togglePreset: (provider: string, modelName: string) => void;
  selectAllPresets: () => void;
  deselectAllPresets: () => void;
  overwriteExisting: boolean;
  setOverwriteExisting: React.Dispatch<React.SetStateAction<boolean>>;
  handleImportPresets: () => Promise<void>;
  importPresetsMutation: ReturnType<typeof useImportSamplerPresets>;
}

export const PresetImportDialog: React.FC<PresetImportDialogProps> = ({
  presetDialogOpen,
  setPresetDialogOpen,
  presetsData,
  selectedPresets,
  togglePreset,
  selectAllPresets,
  deselectAllPresets,
  overwriteExisting,
  setOverwriteExisting,
  handleImportPresets,
  importPresetsMutation,
}) => {
  return (
    <Dialog open={presetDialogOpen} onOpenChange={setPresetDialogOpen}>
      <DialogTrigger asChild>
        <Button variant="outline">
          <Download className="h-4 w-4 mr-2" />
          Import Presets
        </Button>
      </DialogTrigger>
      <DialogContent className="max-w-2xl max-h-[80vh] overflow-hidden flex flex-col">
        <DialogHeader>
          <DialogTitle>Import Recommended Presets</DialogTitle>
          <DialogDescription>
            Select presets to import. These are optimized settings for common models.
          </DialogDescription>
        </DialogHeader>
        <div className="flex-1 overflow-auto py-4 space-y-6">
          {presetsData?.categories?.map((category) => (
            <div key={category.name} className="space-y-2">
              <h4 className="font-semibold text-sm">{category.name}</h4>
              <p className="text-xs text-muted-foreground mb-2">{category.description}</p>
              <div className="space-y-1">
                {category.presets.map((preset) => {
                  const key = `${preset.provider}/${preset.model_name}`;
                  const isSelected = selectedPresets.has(key);
                  return (
                    <button
                      key={key}
                      onClick={() => togglePreset(preset.provider, preset.model_name)}
                      className={`w-full p-2 text-left border rounded-md transition-colors flex items-center gap-2 ${
                        isSelected ? 'border-primary bg-primary/5' : 'hover:bg-muted'
                      }`}
                    >
                      <div className={`h-4 w-4 border rounded flex items-center justify-center ${
                        isSelected ? 'bg-primary border-primary' : 'border-muted-foreground'
                      }`}>
                        {isSelected && <Check className="h-3 w-3 text-primary-foreground" />}
                      </div>
                      <div className="flex-1 min-w-0">
                        <div className="text-sm font-medium truncate">{preset.model_name}</div>
                        <div className="text-xs text-muted-foreground truncate">
                          {preset.description}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
        <DialogFooter className="border-t pt-4 flex-col sm:flex-row gap-2">
          <div className="flex items-center gap-2 flex-1">
            <Checkbox
              id="overwrite"
              checked={overwriteExisting}
              onCheckedChange={(checked) => setOverwriteExisting(checked === true)}
            />
            <label htmlFor="overwrite" className="text-sm text-muted-foreground">
              Overwrite existing configs
            </label>
          </div>
          <div className="flex gap-2">
            <Button variant="outline" size="sm" onClick={selectAllPresets}>
              Select All
            </Button>
            <Button variant="outline" size="sm" onClick={deselectAllPresets}>
              Clear
            </Button>
            <Button
              onClick={handleImportPresets}
              disabled={selectedPresets.size === 0 || importPresetsMutation.isPending}
            >
              {importPresetsMutation.isPending ? (
                <>
                  <Loader2 className="h-4 w-4 mr-2 animate-spin" />
                  Importing...
                </>
              ) : (
                `Import ${selectedPresets.size} Preset${selectedPresets.size !== 1 ? 's' : ''}`
              )}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};
