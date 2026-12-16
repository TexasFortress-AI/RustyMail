// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The mail being decided in the one-at-a-time lane: who wrote, what is suggested
// and why, and one button (and key) for each thing that can be done with it.

import React from 'react';
import { Folder, Paperclip } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useNow } from '@/hooks/useNow';
import { hitDate, senderLabel } from '../search/searchQuery';
import { OUTCOME_LABELS, keyForAction, type ProcessAction, type removalChoice } from './processLogic';
import type { QueueItem } from './processTypes';

const ACTIONS: { action: ProcessAction; label: string }[] = [
  { action: 'respond', label: 'Respond' },
  { action: 'delegate', label: 'Delegate' },
  { action: 'defer', label: 'Defer' },
  { action: 'file', label: 'File' },
  { action: 'forward', label: 'Forward' },
  { action: 'trash', label: 'Delete' },
  { action: 'skip', label: 'Skip' },
];

interface ProcessOneCardProps {
  item: QueueItem;
  removal: ReturnType<typeof removalChoice>;
  onArchive: () => void;
  // "3 of 12"
  position: string;
  isBusy: boolean;
  onAction: (action: ProcessAction) => void;
}

const Key: React.FC<{ action: ProcessAction }> = ({ action }) => (
  <kbd className="ml-1.5 rounded border border-current/30 px-1 text-[10px] opacity-70">{keyForAction(action)}</kbd>
);

const ProcessOneCard: React.FC<ProcessOneCardProps> = ({ item, position, isBusy, onAction, removal, onArchive }) => {
  const now = useNow();
  const folder = item.folders[0];
  const suggestion = item.outcome === 'trash' ? removal?.label ?? 'Choose an archive folder' : OUTCOME_LABELS[item.outcome];
  return (
    <div className="space-y-3" data-testid="process-card">
      <div>
        <div className="flex items-baseline gap-2 text-sm">
          <span className="truncate font-medium">{senderLabel(item.from_name, item.from_address)}</span>
          {item.has_attachments && <Paperclip className="h-3 w-3 shrink-0 text-muted-foreground" aria-label="Has an attachment" />}
          <span className="ml-auto shrink-0 text-xs text-muted-foreground">
            {hitDate(item.date, new Date(now))} · {position}
          </span>
        </div>
        <div className="mt-0.5 font-medium">{item.subject || '(no subject)'}</div>
        <p className="mt-1 line-clamp-2 text-sm text-muted-foreground">{item.preview}</p>
      </div>
      <div className="border-y py-3 text-sm">
        <div>
          <span className="text-muted-foreground">Suggested · </span>
          <span className="font-medium">{suggestion}</span>
          <span className="text-muted-foreground"> · {item.reason}</span>
        </div>
        {folder ? (
          <div className="mt-1.5 flex items-start gap-1.5">
            <Folder className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
            <span>
              <span className="font-medium">{folder.folder}</span>
              <span className="text-muted-foreground"> · {folder.reason}</span>
            </span>
          </div>
        ) : (
          <div className="mt-1.5 text-muted-foreground">No folder suggested: nothing points to one yet.</div>
        )}
        <Button className="mt-3 min-h-9 h-auto whitespace-normal" size="sm" disabled={isBusy || (item.outcome === 'trash' && !removal)} onClick={() => onAction('accept')}>
          Accept: {suggestion}
          {item.outcome === 'file' && folder ? ` in ${folder.folder}` : ''}
          <Key action="accept" />
        </Button>
      </div>
      <div className="grid grid-cols-2 gap-1">
        {removal?.folder && (
          <Button size="sm" variant="outline" disabled={isBusy} onClick={onArchive}>Archive</Button>
        )}
        {ACTIONS.map(({ action, label }) => (
          <Button key={action} size="sm" variant="ghost" className="justify-between" disabled={isBusy} onClick={() => onAction(action)}>
            {label}
            <Key action={action} />
          </Button>
        ))}
      </div>
    </div>
  );
};

export default ProcessOneCard;
