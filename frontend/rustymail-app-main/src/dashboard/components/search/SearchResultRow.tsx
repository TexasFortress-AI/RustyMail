// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// One conversation in the search results, shown by its best matching mail.

import React from 'react';
import { Folder, Paperclip } from 'lucide-react';
import { useNow } from '@/hooks/useNow';
import MarkedText from './MarkedText';
import { hitDate, plainText, senderLabel } from './searchQuery';
import type { Conversation } from './searchTypes';

interface SearchResultRowProps {
  conversation: Conversation;
  isSelected: boolean;
  // Named on the row only when there is more than one account to tell apart.
  accountLabel: string | null;
  onSelect: () => void;
  onPersonChosen: (address: string) => void;
  onFolderChosen: (folder: string) => void;
}

const SearchResultRow: React.FC<SearchResultRowProps> = ({
  conversation,
  isSelected,
  accountLabel,
  onSelect,
  onPersonChosen,
  onFolderChosen,
}) => {
  const now = useNow();
  const { top, matching_mails: matchingMails } = conversation;
  const sender = senderLabel(top.from_name, top.from_address);
  return (
    <li
      className={`border-b border-border px-3 py-2.5 ${isSelected ? 'bg-primary/10' : 'hover:bg-muted/50'}`}
      data-testid="search-result"
    >
      <div className="flex items-baseline gap-2 text-sm">
        <button
          type="button"
          className="truncate font-medium hover:underline disabled:no-underline"
          title={`Only mail from or to ${top.from_address ?? sender}`}
          disabled={!top.from_address}
          onClick={() => top.from_address && onPersonChosen(top.from_address)}
        >
          {sender}
        </button>
        {matchingMails > 1 && (
          <span className="shrink-0 rounded-full bg-muted px-1.5 text-xs text-muted-foreground">
            {matchingMails} mails
          </span>
        )}
        {top.has_attachments && (
          <Paperclip className="h-3 w-3 shrink-0 text-muted-foreground" aria-label="Has an attachment" />
        )}
        <span className="ml-auto shrink-0 text-xs text-muted-foreground">{hitDate(top.date, new Date(now))}</span>
      </div>
      <button
        type="button"
        className="mt-0.5 block w-full text-left"
        aria-current={isSelected}
        aria-label={`Open ${plainText(top.subject) || 'mail without a subject'}`}
        onClick={onSelect}
      >
        <span className="block truncate text-sm">
          {top.subject.length > 0 ? <MarkedText parts={top.subject} /> : '(no subject)'}
        </span>
        <span className="line-clamp-2 text-xs text-muted-foreground">
          <MarkedText parts={top.snippet} />
        </span>
      </button>
      <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
        <button
          type="button"
          className="flex min-w-0 items-center gap-1 hover:text-foreground"
          title={`Only mail in ${top.folder} and its subfolders`}
          onClick={() => onFolderChosen(top.folder)}
        >
          <Folder className="h-3 w-3 shrink-0" />
          <span className="truncate">{top.folder}</span>
        </button>
        {accountLabel && <span className="ml-auto shrink-0 truncate">{accountLabel}</span>}
      </div>
    </li>
  );
};

export default SearchResultRow;
