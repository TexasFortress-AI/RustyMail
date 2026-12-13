// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Above the results while a search is narrowed to one person: how much mail was
// exchanged with them, since when, and where most of it is filed.

import React from 'react';
import { format } from 'date-fns';
import { Folder } from 'lucide-react';
import { usePersonSummary } from './useMailSearch';

const DAY_FORMAT = 'MMM d, yyyy';
const day = (date: string | null) => (date ? format(new Date(date), DAY_FORMAT) : '');

interface PersonHeaderProps {
  address: string;
  onFolderChosen: (folder: string) => void;
}

const PersonHeader: React.FC<PersonHeaderProps> = ({ address, onFolderChosen }) => {
  const { data: person } = usePersonSummary(address);
  if (!person) return null;
  return (
    <div className="border-b border-border bg-muted/30 px-3 py-2.5 text-sm" data-testid="person-header">
      <div className="font-medium">{person.name ?? person.address}</div>
      <div className="text-xs text-muted-foreground">
        {person.name && <span>{person.address} · </span>}
        {person.mails_from} from them, {person.mails_to} to them
        {person.first && person.latest && (
          <span>
            {' '}
            · {day(person.first)} to {day(person.latest)}
          </span>
        )}
      </div>
      {person.folders.length > 0 && (
        <div className="mt-1.5 flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
          {person.folders.map((folder) => (
            <button
              key={`${folder.account_id}|${folder.folder}`}
              type="button"
              className="flex items-center gap-1 hover:text-foreground"
              title={`Only mail in ${folder.folder} and its subfolders`}
              onClick={() => onFolderChosen(folder.folder)}
            >
              <Folder className="h-3 w-3" />
              {folder.folder} ({folder.mails})
            </button>
          ))}
        </div>
      )}
    </div>
  );
};

export default PersonHeader;
