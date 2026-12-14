// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The batch lane: automatic mail grouped by sender. One approval files (or trashes)
// a whole group; a mail can be pulled out first and stays in the inbox.

import React, { useState } from 'react';
import { AlertTriangle } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useNow } from '@/hooks/useNow';
import { hitDate } from '../search/searchQuery';
import FolderPicker, { type PickedFolder } from './FolderPicker';
import type { removalChoice } from './processLogic';
import type { Batch, Outcome } from './processTypes';

export interface BatchApproval {
  batch: Batch;
  uids: number[];
  outcome: Outcome;
  folder: PickedFolder | null;
  remember: boolean;
}

interface BatchGroupProps {
  removal: ReturnType<typeof removalChoice>;
  batch: Batch;
  allFolders: string[];
  isBusy: boolean;
  // The first group answers to the A key, through this handle on its approve button.
  isFirst: boolean;
  approveRef?: React.Ref<HTMLButtonElement>;
  onApprove: (approval: BatchApproval) => void;
  onForgetFolder: (batch: Batch) => void;
}

const BatchGroup: React.FC<BatchGroupProps> = ({ batch, removal, allFolders, isBusy, isFirst, approveRef, onApprove, onForgetFolder }) => {
  const now = useNow();
  const suggested = batch.folders[0]?.folder;
  const [pulledOut, setPulledOut] = useState<number[]>([]);
  const [folder, setFolder] = useState<PickedFolder | null>(suggested ? { folder: suggested, isNew: false } : null);
  const [remember, setRemember] = useState(false);
  const [isChoosing, setIsChoosing] = useState(false);
  const uids = batch.items.map((item) => item.uid).filter((uid) => !pulledOut.includes(uid));
  const isTrash = batch.outcome === 'trash';
  const choice = isTrash ? removal : { outcome: batch.outcome, folder };
  const canApprove = uids.length > 0 && (isTrash ? !!choice : folder !== null) && !isBusy;
  const approval = isTrash
    ? removal ? `${removal.label} all ${uids.length}` : 'Choose an archive folder'
    : folder ? `File all ${uids.length} in ${folder.folder}` : 'Choose a folder first';
  const togglePulledOut = (uid: number) =>
    setPulledOut((current) => (current.includes(uid) ? current.filter((other) => other !== uid) : [...current, uid]));

  return (
    <section className="rounded-lg border border-border" data-testid="batch-group">
      <header className="flex flex-wrap items-center gap-2 border-b border-border bg-muted/30 px-3 py-2 text-sm">
        <span className="font-medium">{batch.label}</span>
        <span className="text-muted-foreground">
          {batch.items.length} {batch.items.length === 1 ? 'mail' : 'mails'}
        </span>
        <div className="ml-auto flex items-center gap-2">
          {!isTrash && (
            <Button size="sm" variant="ghost" onClick={() => setIsChoosing(!isChoosing)}>
              {isChoosing ? 'Done choosing' : 'Choose folder…'}
            </Button>
          )}
          {isTrash && removal?.outcome !== 'trash' && (
            <Button
              size="sm"
              variant="outline"
              disabled={!uids.length || isBusy}
              onClick={() => onApprove({ batch, uids, outcome: 'trash', folder: null, remember: false })}
            >
              Delete all {uids.length}
            </Button>
          )}
          <Button
            size="sm"
            disabled={!canApprove}
            ref={approveRef}
            onClick={() => choice && onApprove({ batch, uids, outcome: choice.outcome, folder: choice.folder, remember: !isTrash && remember })}
          >
            {approval}
            {isFirst && <kbd className="ml-2 text-xs opacity-70">A</kbd>}
          </Button>
        </div>
      </header>
      {isChoosing && (
        <div className="border-b border-border p-3">
          <FolderPicker
            suggestions={batch.folders}
            allFolders={allFolders}
            picked={folder}
            onPick={setFolder}
            sender={batch.label}
            remember={remember}
            onRememberChange={setRemember}
            onForget={() => onForgetFolder(batch)}
          />
        </div>
      )}
      <ul>
        {batch.items.map((item) => {
          const isOut = pulledOut.includes(item.uid);
          return (
            <li key={item.uid} className={`flex items-center gap-2 px-3 py-1.5 text-sm ${isOut ? 'opacity-50' : ''}`}>
              <input
                type="checkbox"
                checked={!isOut}
                aria-label={`Include ${item.subject}`}
                title={isOut ? 'Pulled out: stays in the inbox' : 'Pull out of this batch'}
                onChange={() => togglePulledOut(item.uid)}
              />
              <span className="min-w-0 flex-1 truncate">{item.subject || '(no subject)'}</span>
              {item.odd_one && (
                <span className="flex shrink-0 items-center gap-1 text-xs text-amber-600 dark:text-amber-400">
                  <AlertTriangle className="h-3 w-3" />
                  Unlike the others
                </span>
              )}
              <span className="shrink-0 text-xs text-muted-foreground">{hitDate(item.date, new Date(now))}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
};

interface ProcessBatchesProps {
  removal: ReturnType<typeof removalChoice>;
  batches: Batch[];
  allFolders: string[];
  isBusy: boolean;
  firstApproveRef: React.Ref<HTMLButtonElement>;
  onApprove: (approval: BatchApproval) => void;
  onForgetFolder: (batch: Batch) => void;
}

const ProcessBatches: React.FC<ProcessBatchesProps> = ({ batches, removal, allFolders, isBusy, firstApproveRef, onApprove, onForgetFolder }) => (
  <div className="space-y-3 overflow-y-auto" data-testid="process-batches">
    {batches.map((batch, index) => (
      <BatchGroup
        key={batch.key}
        batch={batch}
        removal={removal}
        allFolders={allFolders}
        isBusy={isBusy}
        isFirst={index === 0}
        approveRef={index === 0 ? firstApproveRef : undefined}
        onApprove={onApprove}
        onForgetFolder={onForgetFolder}
      />
    ))}
  </div>
);

export default ProcessBatches;
