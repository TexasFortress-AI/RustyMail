// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Search screen: every account's mail searched as the top bar's box is typed in,
// one row per conversation on the left and the chosen mail on the right.

import React, { useState } from 'react';
import { Search } from 'lucide-react';
import { useAccount } from '@/contexts/AccountContext';
import EmailBody from '../EmailBody';
import { NOT_IN_A_LIST } from '../emailList/types';
import AnswerCard from './AnswerCard';
import PersonHeader from './PersonHeader';
import SearchFilterChips from './SearchFilterChips';
import SearchResultRow from './SearchResultRow';
import {
  EMPTY_FILTERS,
  isSearchActive,
  neighbourConversation,
  resultSummary,
  searchUrlParams,
  selectedConversation,
} from './searchQuery';
import { useMailSearch } from './useMailSearch';

interface SearchScreenProps {
  // What is typed in the top bar's search box.
  text: string;
  // The results list, so the search box can hand the keyboard to it.
  resultsRef: React.RefObject<HTMLUListElement | null>;
}

const Hint: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div className="flex flex-1 flex-col items-center justify-center gap-2 p-8 text-center text-sm text-muted-foreground">
    <Search className="h-6 w-6" />
    {children}
  </div>
);

const SearchScreen: React.FC<SearchScreenProps> = ({ text, resultsRef }) => {
  const { accounts } = useAccount();
  const [filters, setFilters] = useState(EMPTY_FILTERS);
  const [chosenKey, setChosenKey] = useState<string | null>(null);
  const isActive = isSearchActive(text, filters);
  const { data: results, isError } = useMailSearch(text, filters);
  const conversations = isActive ? (results?.conversations ?? []) : [];
  const open = selectedConversation(conversations, chosenKey);
  const accountLabel = (accountId: string) =>
    accounts.length > 1 ? (accounts.find((account) => account.id === accountId)?.account_name ?? accountId) : null;

  const moveWithArrows = (event: React.KeyboardEvent) => {
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    setChosenKey(neighbourConversation(conversations, chosenKey, step)?.key ?? null);
  };

  return (
    <div className="flex min-h-0 flex-1 gap-6" data-testid="search-screen">
      <div className="flex min-h-0 w-[44%] flex-col overflow-hidden rounded-lg border border-border bg-card">
        <div className="space-y-2 border-b border-border p-3">
          <SearchFilterChips filters={filters} onChange={setFilters} />
          {isActive && results && (
            <div className="text-xs text-muted-foreground" data-testid="search-summary">
              {results.is_question ? 'Mail that may answer this: ' : ''}
              {resultSummary(results)}
            </div>
          )}
        </div>
        {filters.person !== '' && (
          <PersonHeader
            address={filters.person}
            onFolderChosen={(folder) => setFilters({ ...filters, folder })}
          />
        )}
        {isActive && results?.is_question && conversations.length > 0 && (
          <AnswerCard
            searchParams={searchUrlParams(text, filters).toString()}
            onSourceChosen={(source) =>
              setChosenKey(conversations.find((conversation) => conversation.top.id === source.id)?.key ?? chosenKey)
            }
          />
        )}
        {!isActive && (
          <Hint>
            <p>Type in the search box above to search all mail, in every folder and account.</p>
            <p>A word finds every word that starts with it. A question finds the mail that may answer it.</p>
          </Hint>
        )}
        {isActive && isError && <Hint>The search could not be run. Try again in a moment.</Hint>}
        {isActive && results && conversations.length === 0 && <Hint>No mail matches.</Hint>}
        <ul
          ref={resultsRef}
          tabIndex={-1}
          className="min-h-0 flex-1 overflow-y-auto focus:outline-none"
          aria-label="Search results"
          onKeyDown={moveWithArrows}
        >
          {conversations.map((conversation) => (
            <SearchResultRow
              key={conversation.key}
              conversation={conversation}
              isSelected={conversation.key === open?.key}
              accountLabel={accountLabel(conversation.top.account_id)}
              onSelect={() => setChosenKey(conversation.key)}
              onPersonChosen={(person) => setFilters({ ...filters, person })}
              onFolderChosen={(folder) => setFilters({ ...filters, folder })}
            />
          ))}
        </ul>
      </div>
      <div className="min-h-0 flex-1 overflow-hidden">
        <EmailBody
          currentFolder={open?.top.folder ?? ''}
          accountId={open?.top.account_id}
          selectedEmailContext={
            open && { uid: open.top.uid, message_id: open.top.message_id, index: NOT_IN_A_LIST }
          }
        />
      </div>
    </div>
  );
};

export default SearchScreen;
