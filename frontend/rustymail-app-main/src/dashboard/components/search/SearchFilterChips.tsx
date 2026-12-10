// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The chips under the search box that narrow a search: person, date, attachment, folder.

import React from 'react';
import { Calendar, Folder, Paperclip, User, X } from 'lucide-react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SINCE_CHOICES } from './searchQuery';
import type { SearchFilters } from './searchTypes';

const CHIP = 'flex items-center gap-1 rounded-full border px-2.5 py-1 text-xs transition-colors';
const CHIP_OFF = `${CHIP} border-border text-muted-foreground hover:bg-muted/50`;
const CHIP_ON = `${CHIP} border-primary/40 bg-primary/10 text-foreground`;

interface SearchFilterChipsProps {
  filters: SearchFilters;
  onChange: (filters: SearchFilters) => void;
}

// A chip that only exists while its filter is set; pressing it clears the filter.
const SetChip: React.FC<{ icon: React.ReactNode; label: string; clearLabel: string; onClear: () => void }> = ({
  icon,
  label,
  clearLabel,
  onClear,
}) => (
  <button type="button" className={CHIP_ON} onClick={onClear} aria-label={clearLabel} title={clearLabel}>
    {icon}
    <span className="max-w-[16rem] truncate">{label}</span>
    <X className="h-3 w-3" />
  </button>
);

const SearchFilterChips: React.FC<SearchFilterChipsProps> = ({ filters, onChange }) => {
  const since = SINCE_CHOICES.find((choice) => choice.days === filters.sinceDays);
  return (
    <div className="flex flex-wrap items-center gap-2" data-testid="search-filters">
      {filters.person !== '' && (
        <SetChip
          icon={<User className="h-3 w-3" />}
          label={filters.person}
          clearLabel={`Stop narrowing to ${filters.person}`}
          onClear={() => onChange({ ...filters, person: '' })}
        />
      )}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button type="button" className={since ? CHIP_ON : CHIP_OFF}>
            <Calendar className="h-3 w-3" />
            {since ? since.label : 'Any time'}
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start">
          <DropdownMenuItem onClick={() => onChange({ ...filters, sinceDays: null })}>Any time</DropdownMenuItem>
          {SINCE_CHOICES.map((choice) => (
            <DropdownMenuItem key={choice.days} onClick={() => onChange({ ...filters, sinceDays: choice.days })}>
              {choice.label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <button
        type="button"
        className={filters.hasAttachment ? CHIP_ON : CHIP_OFF}
        aria-pressed={filters.hasAttachment}
        onClick={() => onChange({ ...filters, hasAttachment: !filters.hasAttachment })}
      >
        <Paperclip className="h-3 w-3" />
        Has attachment
      </button>
      {filters.folder !== '' && (
        <SetChip
          icon={<Folder className="h-3 w-3" />}
          label={filters.folder}
          clearLabel={`Stop narrowing to the folder ${filters.folder}`}
          onClear={() => onChange({ ...filters, folder: '' })}
        />
      )}
    </div>
  );
};

export default SearchFilterChips;
