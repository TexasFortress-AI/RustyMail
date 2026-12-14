// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React from 'react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Server } from 'lucide-react';
import ServerPickers from './ServerPickers';
import { configuredServerPickersPlace } from './serverPickersSetting';

// The pickers' home in a build that keeps them out of the top bar. A build that
// leaves them in the top bar shows nothing here.
const ModelsTabServerPickers: React.FC = () => {
  if (configuredServerPickersPlace !== 'models-tab') return null;

  return (
    <Card data-testid="models-tab-server-pickers">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <Server className="h-5 w-5" />
          Mail Connection and Assistant
        </CardTitle>
        <CardDescription>
          How the server reads mail, and the AI provider and model the email assistant answers with
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-wrap items-center gap-x-6 gap-y-3">
        <ServerPickers place="models-tab" />
      </CardContent>
    </Card>
  );
};

export default ModelsTabServerPickers;
