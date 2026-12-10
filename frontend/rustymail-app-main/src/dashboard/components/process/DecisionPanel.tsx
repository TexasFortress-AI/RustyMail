// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What a decision still needs from the owner before it is carried out: a folder to
// file in, and for a deferred or delegated mail what to keep track of.

import React, { useState } from 'react';
import { Button } from '@/components/ui/button';
import FolderPicker, { type PickedFolder } from './FolderPicker';
import TaskDetailsFields from './TaskDetailsFields';
import { EMPTY_DETAILS, estimateProblem, qualitiesFrom } from './taskDetails';
import { senderLabel } from '../search/searchQuery';
import type { FollowUpInput, QueueItem } from './processTypes';

export type PanelMode = 'file' | 'defer' | 'delegate';

export interface DecisionDetails {
  folder: PickedFolder | null;
  remember: boolean;
  followUp?: FollowUpInput;
  // Delegating: send the mail on to the person before noting that it waits on them.
  forwardFirst: boolean;
}

interface DecisionPanelProps {
  mode: PanelMode;
  item: QueueItem;
  allFolders: string[];
  isBusy: boolean;
  onConfirm: (details: DecisionDetails) => void;
  onCancel: () => void;
  onForgetFolder: () => void;
}

const TITLES: Record<PanelMode, string> = {
  file: 'File this mail in',
  defer: 'Defer: put this on your Tasks list',
  delegate: 'Delegate: who does this wait on?',
};
const CONFIRM: Record<PanelMode, string> = { file: 'File', defer: 'Defer', delegate: 'Delegate' };
const FIELD = 'h-8 w-full rounded-md border border-input bg-background px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring';

const DecisionPanel: React.FC<DecisionPanelProps> = ({ mode, item, allFolders, isBusy, onConfirm, onCancel, onForgetFolder }) => {
  const suggested = item.folders[0]?.folder;
  const [folder, setFolder] = useState<PickedFolder | null>(suggested ? { folder: suggested, isNew: false } : null);
  const [remember, setRemember] = useState(false);
  const [title, setTitle] = useState(item.subject);
  const [dueOn, setDueOn] = useState('');
  const [personName, setPersonName] = useState('');
  const [personAddress, setPersonAddress] = useState('');
  const [details, setDetails] = useState(EMPTY_DETAILS);
  const needsFollowUp = mode !== 'file';
  const isNamed = title.trim() !== '' && (mode === 'defer' || personName.trim() !== '');
  const isReady = mode === 'file' ? folder !== null : isNamed && estimateProblem(details.estimate) === null;

  const confirm = (forwardFirst: boolean) => {
    if (!isReady || isBusy) return;
    const followUp: FollowUpInput | undefined = needsFollowUp
      ? {
          title: title.trim(),
          due_on: dueOn || undefined,
          person_name: personName.trim() || undefined,
          person_address: personAddress.trim() || undefined,
          notes: details.notes.trim() || undefined,
          qualities: qualitiesFrom(details),
        }
      : undefined;
    onConfirm({ folder, remember, followUp, forwardFirst });
  };

  return (
    <form
      className="space-y-2 rounded-lg border border-primary/30 bg-primary/5 p-3"
      data-testid="decision-panel"
      onSubmit={(event) => {
        event.preventDefault();
        confirm(false);
      }}
      onKeyDown={(event) => event.key === 'Escape' && onCancel()}
    >
      <div className="text-sm font-medium">{TITLES[mode]}</div>
      {mode === 'delegate' && (
        <div className="grid grid-cols-2 gap-2">
          <input autoFocus className={FIELD} placeholder="Their name" aria-label="Their name" value={personName} onChange={(event) => setPersonName(event.target.value)} />
          <input className={FIELD} type="email" placeholder="Their email (optional)" aria-label="Their email" value={personAddress} onChange={(event) => setPersonAddress(event.target.value)} />
        </div>
      )}
      {needsFollowUp && (
        <div className="grid grid-cols-[1fr_auto] gap-2">
          <input autoFocus={mode === 'defer'} className={FIELD} placeholder="What to keep track of" aria-label="What to keep track of" value={title} onChange={(event) => setTitle(event.target.value)} />
          <input className={FIELD} type="date" aria-label="Due on" value={dueOn} onChange={(event) => setDueOn(event.target.value)} />
        </div>
      )}
      {needsFollowUp && <TaskDetailsFields draft={details} onChange={setDetails} />}
      {needsFollowUp && <div className="pt-1 text-xs text-muted-foreground">And the mail itself:</div>}
      <FolderPicker
        suggestions={item.folders}
        allFolders={allFolders}
        picked={folder}
        onPick={setFolder}
        sender={item.from_address ? senderLabel(item.from_name, item.from_address) : null}
        remember={remember}
        onRememberChange={setRemember}
        onForget={onForgetFolder}
        canLeaveInPlace={needsFollowUp}
        focusFinder={!needsFollowUp}
      />
      <div className="flex flex-wrap items-center gap-2 pt-1">
        <Button type="submit" size="sm" disabled={!isReady || isBusy}>
          {CONFIRM[mode]}
          {folder ? ` in ${folder.folder}` : ''} <kbd className="ml-2 text-xs opacity-70">Enter</kbd>
        </Button>
        {mode === 'delegate' && (
          <Button type="button" size="sm" variant="outline" disabled={!isReady || isBusy} onClick={() => confirm(true)}>
            Delegate and forward the mail…
          </Button>
        )}
        <Button type="button" size="sm" variant="ghost" onClick={onCancel}>
          Cancel <kbd className="ml-2 text-xs opacity-70">Esc</kbd>
        </Button>
      </div>
    </form>
  );
};

export default DecisionPanel;
