// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The search box above the email list, with its match count.

import React from 'react';
import { Input } from '../../../components/ui/input';
import { X, Search } from 'lucide-react';
import type { Email } from './types';

interface EmailSearchBarProps {
  focusCount?: number;
  searchQuery: string;
  setSearchQuery: (query: string) => void;
  setCurrentPage: (page: number) => void;
  clearSearch: () => void;
  filteredEmails: Email[];
}

export const EmailSearchBar: React.FC<EmailSearchBarProps> = ({
  searchQuery,
  setSearchQuery,
  setCurrentPage,
  clearSearch,
  focusCount,
  filteredEmails,
}) => {
  return (
    <div className="px-3 py-2 border-b">
      <div className="relative">
        <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted-foreground" />
        <Input
          type="text"
          placeholder={focusCount !== undefined ? 'Find a sender or subject in this inbox…' : 'Search by subject, sender, recipient, or content...'}
          value={searchQuery}
          onChange={(e) => {
            setSearchQuery(e.target.value);
            // A new search starts on page 1
            if (e.target.value) setCurrentPage(1);
          }}
          className="h-8 pl-9 pr-9"
          autoFocus
        />
        {searchQuery && (
          <button
            onClick={clearSearch}
            className="absolute right-3 top-1/2 -translate-y-1/2 p-0.5 hover:bg-muted rounded"
            title="Clear search"
          >
            <X className="h-4 w-4 text-muted-foreground hover:text-foreground" />
          </button>
        )}
      </div>
      {searchQuery && (
        <p className="text-xs text-muted-foreground mt-1">
          Found {(focusCount ?? filteredEmails.length)} matching email{(focusCount ?? filteredEmails.length) !== 1 ? 's' : ''}
        </p>
      )}
    </div>
  );
};
