// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the Process routes answer (GET /process/queue, POST /process/decide, GET /follow-ups).

export type Outcome = 'file' | 'respond' | 'defer' | 'delegate' | 'forward' | 'trash';
export type Lane = 'one_at_a_time' | 'batch';

export interface FolderChoice {
  folder: string;
  reason: string;
  // The owner asked for this folder to be suggested for the sender.
  remembered: boolean;
}

export interface QueueItem {
  id: number;
  uid: number;
  message_id: string | null;
  subject: string;
  from_name: string | null;
  from_address: string | null;
  date: string | null;
  has_attachments: boolean;
  preview: string;
  lane: Lane;
  outcome: Outcome;
  reason: string;
  folders: FolderChoice[];
  odd_one: boolean;
}

export interface Batch {
  key: string;
  label: string;
  outcome: Outcome;
  folders: FolderChoice[];
  items: QueueItem[];
}

export interface ProcessQueue {
  one_at_a_time: QueueItem[];
  batches: Batch[];
}

export interface FollowUpInput {
  title: string;
  person_name?: string;
  person_address?: string;
  // YYYY-MM-DD
  due_on?: string;
}

// What the owner accepted, as POST /process/decide takes it.
export interface DecideRequest {
  account_id: string;
  folder: string;
  uids: number[];
  outcome: Outcome;
  to_folder?: string;
  create_folder?: boolean;
  remember?: boolean;
  follow_up?: FollowUpInput;
}

export interface Decided {
  decision_ids: number[];
  batch_id: string | null;
  to_folder: string | null;
  follow_up_id: number | null;
}

export type FollowUpKind = 'waiting' | 'task';

export interface FollowUp {
  id: number;
  kind: FollowUpKind;
  title: string;
  person_name: string | null;
  person_address: string | null;
  due_on: string | null;
  account_id: string;
  message_id: string | null;
  folder: string | null;
  decision_id: number | null;
  todo_task_id: string | null;
  todo_synced_at: string | null;
  // Whether the entry and its card were both done when last compared.
  todo_done: boolean | null;
  created_at: string;
  done_at: string | null;
}

// What bringing the lists and Todo Tooling into step took (POST /follow-ups/sync).
export interface MirrorStatus {
  // False when Todo Tooling is not set up for this server.
  connected: boolean;
  created?: number;
  changed?: number;
  // What could not be done, an entry per line.
  failed?: string[];
}

// A decision that can still be taken back with Z.
export interface UndoableDecision {
  summary: string;
  decisionId?: number;
  batchId?: string;
}
