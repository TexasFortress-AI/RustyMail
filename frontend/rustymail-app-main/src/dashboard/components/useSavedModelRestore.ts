// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useEffect } from 'react';
import { useAiProviders, useAiModels, useSetAiModel } from '@/dashboard/api/hooks';

// Puts back the model last chosen for the current AI provider. It runs from the top
// bar, which is always on screen, so it works wherever the pickers themselves live.
export function useSavedModelRestore(): void {
  const { data: aiProviders } = useAiProviders();
  const { data: aiModels } = useAiModels();
  const setAiModelMutation = useSetAiModel();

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
}
