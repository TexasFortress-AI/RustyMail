// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { useDebouncedValue } from '../../../hooks/useDebouncedValue';
import { isSearchActive, searchUrlParams } from './searchQuery';
import type { MailSearchResults, PersonSummary, SearchFilters } from './searchTypes';

export const MAIL_SEARCH_QUERY_KEY = 'mail-search';
export const PERSON_SUMMARY_QUERY_KEY = 'person-summary';
// How long typing has to pause before the server is asked.
const TYPING_PAUSE_MS = 200;

/**
 * Searches all mail of every account as the text is typed.
 *
 * The results of the previous text stay on screen until the next ones arrive, so the
 * list does not blink empty between keystrokes.
 */
export function useMailSearch(text: string, filters: SearchFilters) {
  const settledText = useDebouncedValue(text, TYPING_PAUSE_MS);
  const params = searchUrlParams(settledText, filters).toString();
  return useQuery<MailSearchResults>({
    queryKey: [MAIL_SEARCH_QUERY_KEY, params],
    queryFn: async () => {
      const response = await authFetch(`${API_BASE_URL}/dashboard/search?${params}`);
      if (!response.ok) {
        throw new Error('The search failed');
      }
      return response.json();
    },
    enabled: isSearchActive(settledText, filters),
    placeholderData: keepPreviousData,
  });
}

/** The mail exchanged with one address: how much, since when, and where it is filed. */
export function usePersonSummary(address: string) {
  return useQuery<PersonSummary>({
    queryKey: [PERSON_SUMMARY_QUERY_KEY, address],
    queryFn: async () => {
      const params = new URLSearchParams({ address });
      const response = await authFetch(`${API_BASE_URL}/dashboard/search/person?${params}`);
      if (!response.ok) {
        throw new Error('Failed to read the mail exchanged with this person');
      }
      return response.json();
    },
    enabled: address !== '',
  });
}
