// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Choosing where a mail is filed: the suggested folders with the reason for each,
// any other folder found by typing part of its name, or a new one.

import React, { useState } from 'react';
import { Folder, FolderPlus } from 'lucide-react';
import { canCreateFolder, matchingFolders } from './processLogic';
import type { FolderChoice } from './processTypes';

// How many folders typing shows at once.
const MATCHES_SHOWN = 6;

export interface PickedFolder {
  folder: string;
  // The folder does not exist yet and is made when the mail is filed.
  isNew: boolean;
}

interface FolderPickerProps {
  suggestions: FolderChoice[];
  allFolders: string[];
  picked: PickedFolder | null;
  onPick: (picked: PickedFolder | null) => void;
  // Who the folder would be remembered for; without a sender there is nothing to remember.
  sender: string | null;
  remember: boolean;
  onRememberChange: (remember: boolean) => void;
  // Stops suggesting the remembered folder for this sender.
  onForget: () => void;
  // Whether filing is optional here (deferring and delegating can leave the mail in place).
  canLeaveInPlace?: boolean;
  // Puts the cursor in the folder finder when the picker appears.
  focusFinder?: boolean;
}

const ROW = 'flex w-full items-start gap-2 rounded-md border px-2.5 py-1.5 text-left text-sm';
const rowClass = (isPicked: boolean) =>
  `${ROW} ${isPicked ? 'border-primary/50 bg-primary/10' : 'border-border hover:bg-muted/50'}`;

const FolderPicker: React.FC<FolderPickerProps> = ({
  suggestions,
  allFolders,
  picked,
  onPick,
  sender,
  remember,
  onRememberChange,
  onForget,
  canLeaveInPlace = false,
  focusFinder = false,
}) => {
  const [typed, setTyped] = useState('');
  const matches = matchingFolders(allFolders, typed, MATCHES_SHOWN);
  const isPicked = (folder: string) => picked?.folder === folder;
  // Enter in the finder first takes the best match; pressed again it confirms.
  const takeBestMatch = (event: React.KeyboardEvent) => {
    if (event.key !== 'Enter' || matches.length === 0 || isPicked(matches[0])) return;
    event.preventDefault();
    onPick({ folder: matches[0], isNew: false });
  };

  return (
    <div className="space-y-1.5" data-testid="folder-picker">
      {suggestions.map((suggestion) => (
        <div key={suggestion.folder} className="flex items-center gap-2">
          <button
            type="button"
            className={rowClass(isPicked(suggestion.folder))}
            aria-pressed={isPicked(suggestion.folder)}
            onClick={() => onPick({ folder: suggestion.folder, isNew: false })}
          >
            <Folder className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
            <span className="min-w-0">
              <span className="block truncate font-medium">{suggestion.folder}</span>
              <span className="block text-xs text-muted-foreground">{suggestion.reason}</span>
            </span>
          </button>
          {suggestion.remembered && (
            <button type="button" className="shrink-0 text-xs text-muted-foreground underline" onClick={onForget}>
              Forget
            </button>
          )}
        </div>
      ))}
      {canLeaveInPlace && (
        <button type="button" className={rowClass(picked === null)} aria-pressed={picked === null} onClick={() => onPick(null)}>
          Leave the mail where it is
        </button>
      )}
      <input
        type="text"
        value={typed}
        onChange={(event) => setTyped(event.target.value)}
        onKeyDown={takeBestMatch}
        autoFocus={focusFinder}
        placeholder="Another folder: type part of its name"
        aria-label="Find another folder"
        className="h-8 w-full rounded-md border border-input bg-background px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
      />
      {matches.map((folder) => (
        <button key={folder} type="button" className={rowClass(isPicked(folder))} onClick={() => onPick({ folder, isNew: false })}>
          <Folder className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
          <span className="truncate">{folder}</span>
        </button>
      ))}
      {canCreateFolder(allFolders, typed) && (
        <button
          type="button"
          className={rowClass(isPicked(typed.trim()))}
          onClick={() => onPick({ folder: typed.trim(), isNew: true })}
        >
          <FolderPlus className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
          <span className="truncate">Make a new folder “{typed.trim()}”</span>
        </button>
      )}
      {sender && picked && (
        <label className="flex items-center gap-2 pt-1 text-xs text-muted-foreground">
          <input type="checkbox" checked={remember} onChange={(event) => onRememberChange(event.target.checked)} />
          Suggest this folder first for the next mail from {sender}
        </label>
      )}
    </div>
  );
};

export default FolderPicker;
