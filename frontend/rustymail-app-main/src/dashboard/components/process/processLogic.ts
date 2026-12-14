// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Pure rules of the Process screen: its keys, the order of its queue, finding a
// folder by typing, and how a decision and a due date read.

import type { MirrorStatus, Outcome, QueueItem } from './processTypes';

export type ProcessAction =
  | 'accept'
  | 'respond'
  | 'delegate'
  | 'defer'
  | 'file'
  | 'forward'
  | 'trash'
  | 'skip'
  | 'undo';

// One key per decision. Letters work in either case.
export const ACTION_KEYS: Record<string, ProcessAction> = {
  enter: 'accept',
  r: 'respond',
  d: 'delegate',
  t: 'defer',
  f: 'file',
  g: 'forward',
  '#': 'trash',
  s: 'skip',
  z: 'undo',
};

export function actionForKey(key: string): ProcessAction | null {
  return ACTION_KEYS[key.toLowerCase()] ?? null;
}

// The key shown on an action's button.
export function keyForAction(action: ProcessAction): string {
  const key = Object.keys(ACTION_KEYS).find((candidate) => ACTION_KEYS[candidate] === action) ?? '';
  return key === 'enter' ? 'Enter' : key.toUpperCase();
}

export const OUTCOME_LABELS: Record<Outcome, string> = {
  file: 'File',
  respond: 'Respond',
  defer: 'Defer to a task',
  delegate: 'Delegate',
  forward: 'Forward',
  trash: 'Delete',
};

// The empty choice keeps Delete. An archive destination is always chosen by
// the owner, never inferred from a provider or folder name.
export const archiveKey = (accountId: string) => `rustymail_process_archive:${accountId}`;

export function removalChoice(archive: string, folders: string[]) {
  if (!archive) return { outcome: 'trash' as const, folder: null, label: 'Delete' };
  // A stale selection must never silently turn Archive into Delete.
  if (!folders.includes(archive)) return null;
  return { outcome: 'file' as const, folder: { folder: archive, isNew: false }, label: 'Archive' };
}

// Skipped mails go to the end of the queue, in the order they were skipped.
export function queueOrder(items: QueueItem[], skippedUids: number[]): QueueItem[] {
  const skipped = skippedUids
    .map((uid) => items.find((item) => item.uid === uid))
    .filter((item): item is QueueItem => item !== undefined);
  return [...items.filter((item) => !skippedUids.includes(item.uid)), ...skipped];
}

// Folders whose name has every typed word in it, shortest name first.
export function matchingFolders(folders: string[], typed: string, limit: number): string[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  return folders
    .filter((folder) => words.every((word) => folder.toLowerCase().includes(word)))
    .sort((a, b) => a.length - b.length || a.localeCompare(b))
    .slice(0, limit);
}

// A typed name that is no folder yet can be made one.
export function canCreateFolder(folders: string[], typed: string): boolean {
  const name = typed.trim();
  return name !== '' && !folders.some((folder) => folder.toLowerCase() === name.toLowerCase());
}

const DONE_VERBS: Record<Outcome, string> = {
  file: 'Filed',
  respond: 'Answered',
  defer: 'Deferred',
  delegate: 'Delegated',
  forward: 'Forwarded',
  trash: 'Trashed',
};

// What the undo bar says about the last decision.
export function decisionSummary(outcome: Outcome, subject: string, toFolder: string | null, count: number): string {
  const what = count === 1 ? `“${subject || '(no subject)'}”` : `${count} mails`;
  const where = toFolder && outcome !== 'trash' ? `, filed in ${toFolder}` : '';
  return `${DONE_VERBS[outcome]} ${what}${outcome === 'file' ? where.replace(', filed', '') : where}`;
}

export interface MirrorNote {
  text: string;
  // What went wrong, for a closer look.
  detail?: string;
  isProblem: boolean;
  // Whether the note leads to the Connect screen, where this is put right.
  leadsToConnect: boolean;
}

// What a list says about Todo Tooling once it has been asked; nothing before that.
export function mirrorNote(status: MirrorStatus | undefined): MirrorNote | null {
  if (!status) return null;
  if (!status.connected) return { text: 'Kept here only. Connect Todo Tooling', isProblem: false, leadsToConnect: true };
  const failed = status.failed ?? [];
  if (failed.length > 0) {
    const entries = failed.length === 1 ? '1 entry is' : `${failed.length} entries are`;
    return { text: `${entries} not in step with Todo Tooling`, detail: failed.join('\n'), isProblem: true, leadsToConnect: true };
  }
  return { text: 'In step with Todo Tooling', isProblem: false, leadsToConnect: false };
}

export interface DueLabel {
  text: string;
  isOverdue: boolean;
}

const MS_PER_DAY = 86_400_000;

// A due date as the lists show it, counted in whole days from `today` (YYYY-MM-DD).
export function dueLabel(dueOn: string | null, today: string): DueLabel | null {
  if (!dueOn) return null;
  const days = Math.round((Date.parse(dueOn) - Date.parse(today)) / MS_PER_DAY);
  if (Number.isNaN(days)) return null;
  if (days < 0) return { text: `${-days} day${days === -1 ? '' : 's'} overdue`, isOverdue: true };
  if (days === 0) return { text: 'Due today', isOverdue: false };
  if (days === 1) return { text: 'Due tomorrow', isOverdue: false };
  return { text: `Due in ${days} days`, isOverdue: false };
}
