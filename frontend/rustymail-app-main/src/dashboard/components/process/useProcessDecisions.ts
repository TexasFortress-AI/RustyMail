// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useState } from 'react';
import { useToast } from '@/components/ui/use-toast';
import type { PickedFolder } from './FolderPicker';
import { decisionSummary } from './processLogic';
import { PROCESS_FOLDER, useDecide, useUndo } from './useProcessQueue';
import type { FollowUpInput, Outcome, QueueItem, UndoableDecision } from './processTypes';

export interface DecisionChoices {
  folder: PickedFolder | null;
  remember?: boolean;
  followUp?: FollowUpInput;
}

const reason = (error: unknown) => (error instanceof Error ? error.message : 'Something went wrong');

/**
 * Carries decisions out and keeps the last one at hand for an undo. A decision that
 * fails says why and changes nothing, so the mail stays in front of the owner.
 */
export function useProcessDecisions(accountId: string | undefined) {
  const { toast } = useToast();
  const decideMutation = useDecide();
  const undoMutation = useUndo();
  const [last, setLast] = useState<UndoableDecision | null>(null);

  const decide = async (items: QueueItem[], outcome: Outcome, choices: DecisionChoices): Promise<boolean> => {
    if (!accountId || items.length === 0) return false;
    try {
      const decided = await decideMutation.mutateAsync({
        account_id: accountId,
        folder: PROCESS_FOLDER,
        uids: items.map((item) => item.uid),
        outcome,
        to_folder: choices.folder?.folder,
        create_folder: choices.folder?.isNew,
        remember: choices.remember,
        follow_up: choices.followUp,
      });
      setLast({
        summary: decisionSummary(outcome, items[0].subject, decided.to_folder, items.length),
        decisionId: decided.batch_id ? undefined : decided.decision_ids[0],
        batchId: decided.batch_id ?? undefined,
      });
      return true;
    } catch (error) {
      toast({ title: 'Not done', description: reason(error), variant: 'destructive' });
      return false;
    }
  };

  const undo = async () => {
    if (!last) return;
    try {
      const result = await undoMutation.mutateAsync(last);
      const leftOver = result.failed.length > 0 ? ` ${result.failed.length} could not be put back.` : '';
      toast({ title: 'Undone', description: `${last.summary}.${leftOver}` });
      setLast(null);
    } catch (error) {
      toast({ title: 'Not undone', description: reason(error), variant: 'destructive' });
    }
  };

  return { decide, undo, last, isBusy: decideMutation.isPending || undoMutation.isPending };
}
