// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { CACHED_FOLDERS_QUERY_KEY } from '../emailList/useCachedFolders';
import type { DecideRequest, Decided, EntryDetails, FollowUp, FollowUpKind, MirrorStatus, ProcessQueue } from './processTypes';

export const PROCESS_QUEUE_QUERY_KEY = 'process-queue';
export const FOLLOW_UPS_QUERY_KEY = 'follow-ups';
// The folder whose mail is worked through.
export const PROCESS_FOLDER = 'INBOX';
const JSON_HEADERS = { 'Content-Type': 'application/json' };

// The server's own words for what went wrong, when it gave any.
async function failure(response: Response, fallback: string): Promise<Error> {
  const problem = await response.json().catch(() => null);
  return new Error(problem?.error ?? fallback);
}

async function post<T>(path: string, body: unknown, fallback: string): Promise<T> {
  const response = await authFetch(`${API_BASE_URL}/dashboard${path}`, {
    method: 'POST',
    headers: JSON_HEADERS,
    body: JSON.stringify(body),
  });
  if (!response.ok) throw await failure(response, fallback);
  return response.json();
}

/** The inbox in two lanes, each mail with what is suggested for it. */
export function useProcessQueue(accountId: string | undefined) {
  return useQuery<ProcessQueue>({
    queryKey: [PROCESS_QUEUE_QUERY_KEY, accountId],
    queryFn: async () => {
      const params = new URLSearchParams({ account_id: accountId ?? '', folder: PROCESS_FOLDER });
      const response = await authFetch(`${API_BASE_URL}/dashboard/process/queue?${params}`);
      if (!response.ok) throw await failure(response, 'The inbox could not be read');
      return response.json();
    },
    enabled: !!accountId,
    refetchOnMount: 'always',
  });
}

// Everything a decision or its undo can change on screen.
function useRefreshAfterDecision() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all(
      [PROCESS_QUEUE_QUERY_KEY, FOLLOW_UPS_QUERY_KEY, CACHED_FOLDERS_QUERY_KEY, 'emails'].map((key) =>
        queryClient.invalidateQueries({ queryKey: [key] })
      )
    );
}

/** Carries out what the owner accepted for one mail or a batch. */
export function useDecide() {
  const refresh = useRefreshAfterDecision();
  return useMutation<Decided, Error, DecideRequest>({
    mutationFn: (request) => post('/process/decide', request, 'The decision could not be carried out'),
    onSettled: refresh,
  });
}

/** Puts a mail, or every mail of a batch, back where it was. */
export function useUndo() {
  const refresh = useRefreshAfterDecision();
  return useMutation<{ undone: number; failed: string[] }, Error, { decisionId?: number; batchId?: string }>({
    mutationFn: ({ decisionId, batchId }) =>
      post('/process/undo', { decision_id: decisionId, batch_id: batchId }, 'The decision could not be undone'),
    onSettled: refresh,
  });
}

/** The Waiting-for or the Tasks list. */
export function useFollowUps(kind: FollowUpKind) {
  return useQuery<FollowUp[]>({
    queryKey: [FOLLOW_UPS_QUERY_KEY, kind],
    queryFn: async () => {
      const response = await authFetch(`${API_BASE_URL}/dashboard/follow-ups?kind=${kind}`);
      if (!response.ok) throw await failure(response, 'The list could not be read');
      return response.json();
    },
    refetchOnMount: 'always',
  });
}

/** One entry and where the mail it came from is now; nothing is asked for null. */
export function useEntry(id: number | null) {
  return useQuery<EntryDetails>({
    queryKey: [FOLLOW_UPS_QUERY_KEY, 'entry', id],
    queryFn: async () => {
      const response = await authFetch(`${API_BASE_URL}/dashboard/follow-ups/${id}`);
      if (!response.ok) throw await failure(response, 'The entry could not be read');
      return response.json();
    },
    enabled: id !== null,
    retry: false,
  });
}

/** Brings the two lists and Todo Tooling into step, then shows what changed. */
export function useSyncFollowUps() {
  const queryClient = useQueryClient();
  return useMutation<MirrorStatus, Error, void>({
    mutationFn: () => post('/follow-ups/sync', {}, 'Todo Tooling could not be asked'),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: [FOLLOW_UPS_QUERY_KEY] }),
  });
}

/** Ticks an entry of a list off, or puts it back. */
export function useSetFollowUpDone() {
  const queryClient = useQueryClient();
  return useMutation<unknown, Error, { id: number; done: boolean }>({
    mutationFn: ({ id, done }) => post(`/follow-ups/${id}/done`, { done }, 'The entry could not be changed'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: [FOLLOW_UPS_QUERY_KEY] }),
  });
}

/** Stops suggesting the folder the owner asked to remember for a sender. */
export function useForgetFolder(accountId: string | undefined) {
  const queryClient = useQueryClient();
  return useMutation<unknown, Error, string>({
    mutationFn: async (sender) => {
      const params = new URLSearchParams({ account_id: accountId ?? '', sender });
      const response = await authFetch(`${API_BASE_URL}/dashboard/process/remembered-folder?${params}`, {
        method: 'DELETE',
      });
      if (!response.ok) throw await failure(response, 'The folder could not be forgotten');
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: [PROCESS_QUEUE_QUERY_KEY] }),
  });
}

export interface MailText {
  body_text: string | null;
  to_addresses: string[];
}

/** The whole text of one mail, for quoting it in a reply or a forward. */
export async function fetchMailText(accountId: string, folder: string, uid: number): Promise<MailText> {
  const result = await post<{ data?: MailText } & MailText>(
    '/mcp/execute',
    { tool: 'get_email_by_uid', parameters: { uid, folder, account_id: accountId } },
    'The mail could not be read'
  );
  const mail = result.data ?? result;
  return { body_text: mail.body_text ?? null, to_addresses: mail.to_addresses ?? [] };
}
