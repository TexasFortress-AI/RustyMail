// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { FOLLOW_UPS_QUERY_KEY } from '../process/useProcessQueue';
import type { AppConnection, ConnectInput } from './connectionTypes';

export const CONNECTIONS_QUERY_KEY = 'connections';
const CONNECTIONS_URL = `${API_BASE_URL}/dashboard/connections`;
const JSON_HEADERS = { 'Content-Type': 'application/json' };

// One request about a connection; the server's own words when it says no.
async function ask(path: string, init: RequestInit, fallback: string): Promise<AppConnection> {
  const response = await authFetch(`${CONNECTIONS_URL}${path}`, init);
  if (!response.ok) {
    const problem = await response.json().catch(() => null);
    throw new Error(problem?.error ?? fallback);
  }
  return response.json();
}

/** The apps this one can talk to, and how each connection stands. */
export function useConnections() {
  return useQuery<AppConnection[]>({
    queryKey: [CONNECTIONS_QUERY_KEY],
    queryFn: async () => {
      const response = await authFetch(CONNECTIONS_URL);
      if (!response.ok) throw new Error('The connections could not be read');
      return response.json();
    },
    refetchOnMount: 'always',
  });
}

// Shows what a change made of the connection, and of the lists it feeds.
function useShowConnection() {
  const queryClient = useQueryClient();
  return (changed: AppConnection) => {
    queryClient.setQueryData<AppConnection[]>([CONNECTIONS_QUERY_KEY], (shown) =>
      shown?.map((connection) => (connection.app === changed.app ? changed : connection))
    );
    return queryClient.invalidateQueries({ queryKey: [FOLLOW_UPS_QUERY_KEY] });
  };
}

/** Connects with an address and token. The server tries them before keeping them. */
export function useConnect() {
  return useMutation<AppConnection, Error, ConnectInput>({
    mutationFn: ({ app, url, token }) =>
      ask(`/${app}`, { method: 'PUT', headers: JSON_HEADERS, body: JSON.stringify({ url, token }) }, 'The app could not be connected'),
    onSuccess: useShowConnection(),
  });
}

/** Turns the app on or off. The server keeps it that way. */
export function useSwitchApp() {
  return useMutation<AppConnection, Error, { app: string; enabled: boolean }>({
    mutationFn: ({ app, enabled }) =>
      ask(`/${app}/enabled`, { method: 'PUT', headers: JSON_HEADERS, body: JSON.stringify({ enabled }) }, 'The app could not be switched'),
    onSuccess: useShowConnection(),
  });
}

/** Tries the connection as it is now. */
export function useTestConnection() {
  return useMutation<AppConnection, Error, string>({
    mutationFn: (app) => ask(`/${app}/test`, { method: 'POST' }, 'The connection could not be tried'),
    onSuccess: useShowConnection(),
  });
}

/** Forgets the connection and its token. */
export function useDisconnect() {
  return useMutation<AppConnection, Error, string>({
    mutationFn: (app) => ask(`/${app}`, { method: 'DELETE' }, 'The app could not be disconnected'),
    onSuccess: useShowConnection(),
  });
}
