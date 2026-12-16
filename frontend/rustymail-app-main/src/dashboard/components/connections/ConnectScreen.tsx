// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Connect screen: the other apps this one talks to.

import { NativeTools } from '../NativeTools';
import React from 'react';
import AppConnectionCard from './AppConnectionCard';
import { useConnections } from './useConnections';

const ConnectScreen: React.FC = () => {
  const { data: connections, isError } = useConnections();
  return (
    <div className="mx-auto w-full max-w-3xl flex-1 space-y-4 overflow-y-auto" data-testid="connect-screen">
      <div>
        <h1 className="text-lg font-medium">Connect</h1>
        <p className="text-sm text-muted-foreground">Choose which apps can work with your mail.</p>
      </div>
      <NativeTools action="setupClaude" />
      {isError && <p className="text-sm text-destructive">The connections could not be read.</p>}
      {connections?.map((connection) => <AppConnectionCard key={connection.app} connection={connection} />)}
    </div>
  );
};

export default ConnectScreen;
