// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The list of saved sampler configs; choosing one opens it.

import React from 'react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import type { useSamplerConfigs } from '../../api/hooks';

interface SavedConfigsCardProps {
  existingConfigs: ReturnType<typeof useSamplerConfigs>['data'];
  selectedProvider: string;
  selectedModel: string;
  setSelectedProvider: React.Dispatch<React.SetStateAction<string>>;
  setSelectedModel: React.Dispatch<React.SetStateAction<string>>;
}

export const SavedConfigsCard: React.FC<SavedConfigsCardProps> = ({
  existingConfigs,
  selectedProvider,
  selectedModel,
  setSelectedProvider,
  setSelectedModel,
}) => {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Saved Configurations</CardTitle>
        <CardDescription>
          Click to load and edit a saved configuration
        </CardDescription>
      </CardHeader>
      <CardContent>
        <div className="space-y-2">
          {existingConfigs.configs.map((config) => (
            <button
              key={`${config.provider}-${config.model_name}`}
              onClick={() => {
                setSelectedProvider(config.provider);
                setSelectedModel(config.model_name);
              }}
              className={`w-full p-3 text-left border rounded-md hover:bg-muted transition-colors ${
                selectedProvider === config.provider && selectedModel === config.model_name
                  ? 'border-primary bg-muted'
                  : ''
              }`}
            >
              <div className="font-medium">{config.provider}</div>
              <div className="text-sm text-muted-foreground truncate">
                {config.model_name}
              </div>
              {config.description && (
                <div className="text-xs text-muted-foreground mt-1">
                  {config.description}
                </div>
              )}
            </button>
          ))}
        </div>
      </CardContent>
    </Card>
  );
};
