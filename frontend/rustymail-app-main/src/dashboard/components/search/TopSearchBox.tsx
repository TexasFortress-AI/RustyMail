// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The search box in the top bar. "/" puts the cursor in it from anywhere, and the
// down arrow or Enter hands the keyboard to the results.

import React, { useEffect, useRef } from 'react';
import { Search, X } from 'lucide-react';

const FOCUS_KEY = '/';

// Whether a key press is going into a field, where "/" is just a character.
function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}

interface TopSearchBoxProps {
  text: string;
  onTextChange: (text: string) => void;
  // Called when the box is focused or submitted: the Search screen should show.
  onSearchWanted: () => void;
  resultsRef: React.RefObject<HTMLUListElement | null>;
}

const TopSearchBox: React.FC<TopSearchBoxProps> = ({ text, onTextChange, onSearchWanted, resultsRef }) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const focusOnSlash = (event: KeyboardEvent) => {
      if (event.key !== FOCUS_KEY || event.metaKey || event.ctrlKey || event.altKey || isTyping(event.target)) return;
      event.preventDefault();
      inputRef.current?.focus();
      inputRef.current?.select();
    };
    window.addEventListener('keydown', focusOnSlash);
    return () => window.removeEventListener('keydown', focusOnSlash);
  }, []);

  const handKeyboardToResults = (event: React.KeyboardEvent) => {
    if (event.key !== 'ArrowDown' && event.key !== 'Enter') return;
    event.preventDefault();
    onSearchWanted();
    resultsRef.current?.focus();
  };

  return (
    <div className="relative min-w-[160px] flex-1 max-w-xl" data-testid="top-search-box">
      <Search className="pointer-events-none absolute left-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
      <input
        ref={inputRef}
        type="search"
        value={text}
        onChange={(event) => {
          onTextChange(event.target.value);
          onSearchWanted();
        }}
        onKeyDown={handKeyboardToResults}
        placeholder="Search all mail, or ask a question"
        aria-label="Search all mail"
        className="h-8 w-full rounded-md border border-input bg-background pl-8 pr-8 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring [&::-webkit-search-cancel-button]:hidden"
      />
      {text === '' ? (
        <kbd className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 rounded border border-border px-1 text-xs text-muted-foreground">
          {FOCUS_KEY}
        </kbd>
      ) : (
        <button
          type="button"
          className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
          aria-label="Clear the search"
          onClick={() => {
            onTextChange('');
            inputRef.current?.focus();
          }}
        >
          <X className="h-4 w-4" />
        </button>
      )}
    </div>
  );
};

export default TopSearchBox;
