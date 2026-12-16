// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Waiting-for list (what people owe you) or the Tasks list (what you mean to
// do): filled by the decisions made in Process, ticked off here.

import React, { useEffect } from 'react';
import { format } from 'date-fns';
import { Folder } from 'lucide-react';
import { dueLabel, mirrorNote } from './processLogic';
import { useFollowUps, useSetFollowUpDone, useSyncFollowUps } from './useProcessQueue';
import type { FollowUp, FollowUpKind } from './processTypes';

const TEXT: Record<FollowUpKind, { title: string; empty: string }> = {
  waiting: {
    title: 'Waiting for',
    empty: 'Nothing is waiting on anyone. Delegating a mail in Process puts it here.',
  },
  task: {
    title: 'Tasks',
    empty: 'No tasks. Deferring a mail in Process puts it here.',
  },
};
const ISO_DAY = 'yyyy-MM-dd';

const FollowUpRow: React.FC<{ entry: FollowUp; today: string; onOpen: () => void }> = ({ entry, today, onOpen }) => {
  const setDone = useSetFollowUpDone();
  const isDone = entry.done_at !== null;
  const due = isDone ? null : dueLabel(entry.due_on, today);
  return (
    <li className="flex items-start gap-3 border-b border-border px-4 py-2.5" data-testid="follow-up">
      <input
        type="checkbox"
        className="mt-1"
        checked={isDone}
        aria-label={`${isDone ? 'Put back' : 'Tick off'} ${entry.title}`}
        onChange={() => setDone.mutate({ id: entry.id, done: !isDone })}
      />
      <div className={`min-w-0 flex-1 ${isDone ? 'text-muted-foreground line-through' : ''}`}>
        <button type="button" className="text-left text-sm hover:underline" title="Show this entry and its mail" onClick={onOpen}>
          {entry.title}
        </button>
        <div className="mt-0.5 flex flex-wrap items-center gap-x-3 text-xs text-muted-foreground no-underline">
          {entry.person_name && <span>{entry.person_name}</span>}
          {due && <span className={due.isOverdue ? 'font-medium text-destructive' : ''}>{due.text}</span>}
          {entry.folder && (
            <span className="flex items-center gap-1">
              <Folder className="h-3 w-3" />
              {entry.folder}
            </span>
          )}
        </div>
      </div>
      <span
        className="shrink-0 rounded-full border border-border px-2 py-0.5 text-xs text-muted-foreground"
        title={entry.todo_task_id ? 'This entry has a card in Todo Tooling' : 'Kept here only: not copied to Todo Tooling'}
      >
        {entry.todo_task_id ? 'In Todo Tooling' : 'Local only'}
      </span>
    </li>
  );
};

interface FollowUpListProps {
  kind: FollowUpKind;
  onConnect: () => void;
  onOpenEntry: (id: number) => void;
}

const FollowUpList: React.FC<FollowUpListProps> = ({ kind, onConnect, onOpenEntry }) => {
  const { data: entries, isError } = useFollowUps(kind);
  // Opening a list brings it and Todo Tooling into step.
  const { mutate: syncWithTodoTooling, data: mirrorStatus, isError: syncFailed } = useSyncFollowUps();
  useEffect(() => syncWithTodoTooling(), [syncWithTodoTooling]);
  const mirror = mirrorNote(mirrorStatus);
  const today = format(new Date(), ISO_DAY);
  const open = entries?.filter((entry) => entry.done_at === null).length ?? 0;
  return (
    <div className="mx-auto flex min-h-0 w-full max-w-3xl flex-1 flex-col overflow-hidden rounded-lg border border-border bg-card" data-testid={`follow-ups-${kind}`}>
      <div className="border-b border-border px-4 py-3">
        <span className="font-medium">{TEXT[kind].title}</span>
        <span className="ml-2 text-sm text-muted-foreground">{open} open</span>
        {mirror && (
          <button
            type="button"
            className={`float-right text-xs ${mirror.isProblem ? 'text-destructive' : 'text-muted-foreground'} ${mirror.leadsToConnect ? 'underline-offset-2 hover:underline' : 'cursor-default'}`}
            title={mirror.detail}
            disabled={!mirror.leadsToConnect}
            onClick={onConnect}
            data-testid="mirror-note"
          >
            {mirror.text}
          </button>
        )}
        {syncFailed && <span className="float-right text-xs text-destructive">Todo Tooling could not be asked</span>}
      </div>
      {isError && <p className="p-6 text-sm text-destructive">The list could not be read.</p>}
      {entries?.length === 0 && <p className="p-6 text-sm text-muted-foreground">{TEXT[kind].empty}</p>}
      <ul className="min-h-0 flex-1 overflow-y-auto">
        {entries?.map((entry) => <FollowUpRow key={entry.id} entry={entry} today={today} onOpen={() => onOpenEntry(entry.id)} />)}
      </ul>
    </div>
  );
};

export default FollowUpList;
