// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Process screen: the inbox worked through with one decision per mail. Mail
// from people is decided one at a time, automatic mail a sender at a time. Nothing
// is filed, sent or handed on until the owner accepts it, and the last decision can
// be undone.

import { NativeTools } from '../NativeTools';
import React, { useEffect, useRef, useState } from 'react';
import { Undo2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useAccount } from '@/contexts/AccountContext';
import { isTyping } from '../../utils/isTyping';
import EmailBody from '../EmailBody';
import { SendMailDialog } from '../SendMailDialog';
import { useShownMail } from '../emailList/useShownMail';
import { useCachedFolders } from '../emailList/useCachedFolders';
import DecisionPanel, { type DecisionDetails, type PanelMode } from './DecisionPanel';
import type { PickedFolder } from './FolderPicker';
import ProcessBatches from './ProcessBatches';
import ProcessOneCard from './ProcessOneCard';
import { actionForKey, archiveKey, removalChoice, queueOrder, type ProcessAction } from './processLogic';
import { useProcessDecisions, type DecisionChoices } from './useProcessDecisions';
import { PROCESS_FOLDER, fetchMailText, useForgetFolder, useProcessQueue, type MailText } from './useProcessQueue';
import type { Outcome, QueueItem } from './processTypes';

type LaneTab = 'one' | 'batches';
const BATCH_APPROVE_KEY = 'a';

// A reply or a forward being written; once it is sent, `then` is carried out.
interface Compose {
  mode: 'reply' | 'forward';
  item: QueueItem;
  text: MailText;
  then: { outcome: Outcome } & DecisionChoices;
}

const suggestedFolder = (item: QueueItem): PickedFolder | null =>
  item.folders[0] ? { folder: item.folders[0].folder, isNew: false } : null;

// A key pressed on a focused button already presses that button.
const pressesAButton = (event: KeyboardEvent) =>
  event.key === 'Enter' && event.target instanceof HTMLElement && event.target.closest('button, a') !== null;

interface ProcessScreenProps {
  // Whether this screen is the one showing, so its keys only act then.
  isActive: boolean;
  // Takes an owner with no mail account yet to where one is added.
  onAddAccount: () => void;
}

const ProcessScreen: React.FC<ProcessScreenProps> = (props) => {
  const { currentAccount } = useAccount();
  return <AccountProcess key={currentAccount?.id} {...props} />;
};

const AccountProcess: React.FC<ProcessScreenProps> = ({ isActive, onAddAccount }) => {
  const { currentAccount } = useAccount();
  const accountId = currentAccount?.id;
  const { data: queue, isLoading, isError } = useProcessQueue(accountId);
  const { data: foldersData } = useCachedFolders(accountId);
  const allFolders = foldersData?.folders ?? [];
  const [archive, setArchive] = useState(() => accountId ? localStorage.getItem(archiveKey(accountId)) ?? '' : '');
  const destinations = allFolders.filter((name) => name.toUpperCase() !== PROCESS_FOLDER);
  const removal = removalChoice(archive, destinations);
  const chooseArchive = (folder: string) => {
    if (!accountId) return;
    localStorage.setItem(archiveKey(accountId), folder);
    setArchive(folder);
  };
  const { decide, undo, last, isBusy } = useProcessDecisions(accountId);
  const forgetFolder = useForgetFolder(accountId);
  const [lane, setLane] = useState<LaneTab>('one');
  const [skipped, setSkipped] = useState<number[]>([]);
  const [panel, setPanel] = useState<PanelMode | null>(null);
  const [compose, setCompose] = useState<Compose | null>(null);
  const firstBatchApprove = useRef<HTMLButtonElement>(null);

  const ordered = queueOrder(queue?.one_at_a_time ?? [], skipped);
  const item: QueueItem | undefined = ordered[0];
  const shownMail = useShownMail(item?.uid, item?.message_id);
  const batches = queue?.batches ?? [];
  const batchMails = batches.reduce((sum, batch) => sum + batch.items.length, 0);

  const openCompose = async (mode: Compose['mode'], mail: QueueItem, then: Compose['then']) => {
    if (!accountId) return;
    const text = await fetchMailText(accountId, PROCESS_FOLDER, mail.uid).catch(() => ({
      body_text: mail.preview,
      to_addresses: [],
    }));
    setCompose({ mode, item: mail, text, then });
  };

  const act = (action: ProcessAction) => {
    if (action === 'undo') return void undo();
    if (!item || isBusy) return;
    const folder = suggestedFolder(item);
    switch (action) {
      case 'accept':
        if (item.outcome === 'trash') {
          if (removal) void decide([item], removal.outcome, { folder: removal.folder });
          return;
        }
        if (item.outcome === 'file' && folder) return void decide([item], 'file', { folder });
        return act(item.outcome);
      case 'file':
      case 'defer':
      case 'delegate':
        return setPanel(action);
      case 'respond':
        return void openCompose('reply', item, { outcome: 'respond', folder });
      case 'forward':
        return void openCompose('forward', item, { outcome: 'forward', folder });
      case 'trash':
        return void decide([item], 'trash', { folder: null });
      case 'skip':
        return setSkipped((current) => [...current.filter((uid) => uid !== item.uid), item.uid]);
    }
  };

  const confirmPanel = async (mode: PanelMode, details: DecisionDetails) => {
    if (!item) return;
    if (details.forwardFirst) {
      setPanel(null);
      return openCompose('forward', item, { outcome: 'delegate', ...details });
    }
    if (await decide([item], mode, details)) setPanel(null);
  };

  // Keys act on what is on screen, so they always see this render's state.
  const onKey = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey || panel || compose) return;
    if (isTyping(event.target) || pressesAButton(event)) return;
    const action = actionForKey(event.key);
    if (lane === 'batches') {
      if (event.key.toLowerCase() === BATCH_APPROVE_KEY) firstBatchApprove.current?.click();
      if (action === 'undo') act(action);
      return;
    }
    if (action) {
      event.preventDefault();
      act(action);
    }
  };
  const latestOnKey = useRef(onKey);
  useEffect(() => {
    latestOnKey.current = onKey;
  });
  useEffect(() => {
    if (!isActive) return;
    const listener = (event: KeyboardEvent) => latestOnKey.current(event);
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, [isActive]);

  const laneTab = (tab: LaneTab, label: string, count: number) => (
    <button
      type="button"
      className={`shrink-0 whitespace-nowrap rounded-md px-2 py-1.5 text-sm ${lane === tab ? 'bg-primary/10 font-medium' : 'text-muted-foreground hover:bg-muted/50'}`}
      aria-pressed={lane === tab}
      onClick={() => setLane(tab)}
    >
      {label} <span className="text-muted-foreground">{count}</span>
    </button>
  );

  return (
    <div className="flex min-h-0 flex-1" data-testid="process-screen">
      <div className={`flex min-h-0 flex-col p-3 ${lane === 'one' ? 'w-[32%] min-w-[290px] max-w-[400px] border-r' : 'mx-auto w-full max-w-4xl'}`}>
        <div className="flex flex-wrap items-center gap-1">
          {laneTab('one', 'One at a time', ordered.length)}
          {laneTab('batches', 'Batches', batchMails)}
          {last && (
            <Button size="sm" variant="ghost" className="ml-auto min-w-0" disabled={isBusy} onClick={() => act('undo')}>
              <Undo2 className="mr-1.5 h-4 w-4 shrink-0" />
              <span className="truncate">Undo: {last.summary}</span>
              <kbd className="ml-2 text-xs opacity-70">Z</kbd>
            </Button>
          )}
        </div>
        {accountId && (
          <label className="flex items-center gap-2 text-sm text-muted-foreground">
            Trash suggestions
            <select
              className="min-w-0 flex-1 rounded-md border bg-background p-1.5 text-foreground"
              value={archive}
              disabled={isBusy}
              onChange={(event) => chooseArchive(event.target.value)}
            >
              <option value="">Delete (move to Trash)</option>
              {!removal && <option disabled value={archive}>Choose another archive folder</option>}
              <optgroup label="Archive in">
                {destinations.map((name) => <option key={name} value={name}>Archive in {name}</option>)}
              </optgroup>
            </select>
          </label>
        )}
        {accountId && <NativeTools action="reviewMoves" />}
        <div className="min-h-0 flex-1 overflow-y-auto pt-3">
          {!accountId && (
            <div className="space-y-3 text-sm text-muted-foreground">
              <p>There is no mail to work through yet.</p>
              <Button size="sm" onClick={onAddAccount}>
                Add a mail account
              </Button>
            </div>
          )}
          {isLoading && <p className="text-sm text-muted-foreground">Reading the inbox…</p>}
          {isError && <p className="text-sm text-destructive">The inbox could not be read.</p>}
          {lane === 'one' && queue && !item && (
            <p className="text-sm text-muted-foreground">Nothing left to decide one at a time.</p>
          )}
          {lane === 'one' && item && !panel && (
            <ProcessOneCard
              removal={removal}
              item={item}
              position={`1 of ${ordered.length}`}
              isBusy={isBusy}
              onAction={act}
              onArchive={() => removal?.folder && void decide([item], 'file', { folder: removal.folder })}
            />
          )}
          {lane === 'one' && item && panel && (
            <DecisionPanel
              key={`${item.uid}-${panel}`}
              mode={panel}
              item={item}
              allFolders={allFolders}
              isBusy={isBusy}
              onConfirm={(details) => void confirmPanel(panel, details)}
              onCancel={() => setPanel(null)}
              onForgetFolder={() => item.from_address && forgetFolder.mutate(item.from_address)}
            />
          )}
          {lane === 'batches' && queue && batches.length === 0 && (
            <p className="text-sm text-muted-foreground">No automatic mail is waiting.</p>
          )}
          {lane === 'batches' && (
            <ProcessBatches
              batches={batches}
              removal={removal}
              allFolders={allFolders}
              isBusy={isBusy}
              firstApproveRef={firstBatchApprove}
              onForgetFolder={(batch) => forgetFolder.mutate(batch.key)}
              onApprove={({ batch, uids, outcome, folder, remember }) =>
                void decide(batch.items.filter((mail) => uids.includes(mail.uid)), outcome, { folder, remember })
              }
            />
          )}
        </div>
      </div>
      {lane === 'one' && (
        <div className="min-h-0 min-w-0 flex-1 overflow-hidden">
          <EmailBody
            currentFolder={PROCESS_FOLDER}
            selectedEmailContext={shownMail}
          />
        </div>
      )}
      {compose && (
        <SendMailDialog
          open
          onOpenChange={(open) => !open && setCompose(null)}
          accountEmail={currentAccount?.email_address}
          mode={compose.mode}
          originalEmail={{
            subject: compose.item.subject,
            from_address: compose.item.from_address,
            from_name: compose.item.from_name,
            to_addresses: compose.text.to_addresses,
            body_text: compose.text.body_text,
          }}
          emailContext={{ uid: compose.item.uid, folder: PROCESS_FOLDER }}
          forwardTo={compose.then.followUp?.person_address}
          onSuccess={() => void decide([compose.item], compose.then.outcome, compose.then)}
        />
      )}
    </div>
  );
};

export default ProcessScreen;
