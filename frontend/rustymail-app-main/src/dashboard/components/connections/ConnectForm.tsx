// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The address and token of another app. The token is typed here once, sent to
// the server and cleared; it is never shown again.

import React, { useState } from 'react';
import { Button } from '@/components/ui/button';
import { connectProblem } from './connectionLogic';
import { useConnect } from './useConnections';
import type { AppConnection } from './connectionTypes';

const FIELD = 'mt-1 w-full rounded-md border border-border bg-background px-3 py-1.5 text-sm';

const ConnectForm: React.FC<{ connection: AppConnection; onDone: () => void; onCancel?: () => void }> = ({
  connection,
  onDone,
  onCancel,
}) => {
  const [url, setUrl] = useState(connection.url);
  const [token, setToken] = useState('');
  const connect = useConnect();
  const problem = connectProblem(url, token);
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (problem) return;
    connect.mutate({ app: connection.app, url, token }, { onSuccess: () => { setToken(''); onDone(); } });
  };
  return (
    <form onSubmit={submit} className="mt-4 space-y-3" data-testid={`connect-form-${connection.app}`}>
      <label className="block text-sm">
        Token
        <input
          type="password"
          autoComplete="off"
          className={FIELD}
          value={token}
          onChange={(event) => setToken(event.target.value)}
          placeholder={`The token ${connection.name} gives you for other apps`}
        />
      </label>
      <label className="block text-sm">
        Address
        <input type="url" className={FIELD} value={url} onChange={(event) => setUrl(event.target.value)} />
      </label>
      {url.trim() && url.trim() !== connection.url && (
        <p className="break-words text-sm" role="status">
          If you connect, the entry details listed above will sync to <strong>{url.trim()}</strong>.
        </p>
      )}
      <p className="text-xs text-muted-foreground">
        The token is tried first and kept only if {connection.name} accepts it. It is kept on this computer and is not
        shown again.
      </p>
      {connect.isError && <p className="text-sm text-destructive" role="alert">{connect.error.message}</p>}
      <div className="flex items-center gap-2">
        <Button type="submit" size="sm" disabled={problem !== null || connect.isPending}>
          {connect.isPending ? 'Trying…' : 'Connect'}
        </Button>
        {onCancel && (
          <Button type="button" size="sm" variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
        )}
        {token && problem && <span className="text-xs text-muted-foreground">{problem}</span>}
      </div>
    </form>
  );
};

export default ConnectForm;
