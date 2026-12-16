// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// One entry of the Waiting-for or the Tasks list in full: what it is, where the
// mail it came from is filed, and that mail itself. Opened from a list, or by a
// link from the entry's card in Todo Tooling.

import React from 'react';
import { format } from 'date-fns';
import { Folder } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import EmailBody from '../EmailBody';
import { useShownMail } from '../emailList/useShownMail';
import { dueLabel } from './processLogic';
import { qualityLabels } from './taskDetails';
import { useEntry, useSetFollowUpDone } from './useProcessQueue';
import type { EntryDetails } from './processTypes';

const ISO_DAY = 'yyyy-MM-dd';
const CHIP = 'rounded-full border border-border px-2 py-0.5 text-xs text-muted-foreground';

const About: React.FC<{ details: EntryDetails }> = ({ details: { entry, mail } }) => {
  const isDone = entry.done_at !== null;
  const due = isDone ? null : dueLabel(entry.due_on, format(new Date(), ISO_DAY));
  const folder = mail?.folder ?? entry.folder;
  return (
    <div className="space-y-3 text-sm">
      <div className="flex flex-wrap items-center gap-2">
        <span className={CHIP}>{entry.kind === 'waiting' ? `Waiting for ${entry.person_name ?? 'someone'}` : 'Task'}</span>
        {isDone && <span className={CHIP}>Done</span>}
        {due && <span className={`${CHIP} ${due.isOverdue ? 'border-destructive/50 text-destructive' : ''}`}>{due.text}</span>}
        {qualityLabels(entry.qualities).map((label) => (
          <span key={label} className={CHIP}>{label}</span>
        ))}
        <span className={CHIP}>{entry.todo_task_id ? 'In Todo Tooling' : 'Local only'}</span>
      </div>
      {entry.notes && <p className="whitespace-pre-wrap" data-testid="entry-notes">{entry.notes}</p>}
      {entry.qualities.gain && <p className="text-muted-foreground">Gain: {entry.qualities.gain}</p>}
      <div className="rounded-md border border-border bg-muted/30 px-3 py-2" data-testid="entry-where">
        <div className="text-xs text-muted-foreground">Where to find the mail</div>
        <div className="mt-0.5 flex flex-wrap items-center gap-x-2">
          <span>{entry.account_id}</span>
          {folder && (
            <span className="flex items-center gap-1">
              <Folder className="h-3.5 w-3.5" />
              {folder}
            </span>
          )}
        </div>
        {!mail && (
          <div className="mt-1 text-xs text-muted-foreground">
            {entry.message_id
              ? 'The mail is not in this computer\'s copy of the mailbox right now, so it cannot be shown here.'
              : 'This entry does not name a mail.'}
          </div>
        )}
      </div>
    </div>
  );
};

const EntryDialog: React.FC<{ entryId: number | null; onClose: () => void }> = ({ entryId, onClose }) => {
  const { data: details, isError, error } = useEntry(entryId);
  const setDone = useSetFollowUpDone();
  const isDone = details?.entry.done_at != null;
  const shownMail = useShownMail(details?.mail?.uid, details?.entry.message_id);
  return (
    <Dialog open={entryId !== null} onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent className="flex max-h-[90vh] max-w-3xl flex-col" data-testid="entry-dialog">
        <DialogHeader>
          <DialogTitle>{details?.entry.title ?? (isError ? 'This entry cannot be shown' : 'Opening…')}</DialogTitle>
          <DialogDescription>
            {isError ? `${error.message} It may have been undone.` : 'An entry of your lists, and the mail it came from.'}
          </DialogDescription>
        </DialogHeader>
        {details && <About details={details} />}
        {details?.mail && (
          <div className="min-h-[14rem] flex-1 overflow-hidden" data-testid="entry-mail">
            <EmailBody
              currentFolder={details.mail.folder}
              selectedEmailContext={shownMail}
              accountId={details.entry.account_id}
            />
          </div>
        )}
        {details && (
          <div className="flex justify-end gap-2">
            <Button size="sm" variant="outline" disabled={setDone.isPending} onClick={() => setDone.mutate({ id: details.entry.id, done: !isDone })}>
              {isDone ? 'Put back on the list' : 'Tick off'}
            </Button>
            <Button size="sm" onClick={onClose}>
              Close
            </Button>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
};

export default EntryDialog;
