// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Types shared by the email list and its parts.

import type { Section } from './inbox';

export interface Email {
  sender_key?: string | null;
  id: number;
  uid: number;
  message_id: string | null;
  subject: string | null;
  from_address: string | null;
  from_name: string | null;
  to_addresses: string[];
  date: string | null;
  internal_date: string | null;
  flags: string[];
  body_text: string | null;
  body_html?: string | null;
  has_attachments: boolean;
}

export interface EmailListResponse {
  sections?: Section[];
  emails: Email[];
  folder: string;
  count: number;
}

export interface CachedFolderDetail {
  name: string;
  total_messages: number;
  unseen_messages: number;
  cached_count: number;
  last_sync: string | null;
}

export interface CachedFoldersResponse {
  account_id: string;
  folders: string[];
  folder_details: CachedFolderDetail[];
}

// The `index` of a mail that was not opened from a page of the mail list.
export const NOT_IN_A_LIST = -1;

export interface EmailContext {
  uid: number;
  message_id: string | null;
  // The mail's place in its folder's list, or NOT_IN_A_LIST.
  index: number;
}

export interface EmailListProps {
  currentFolder: string;
  setCurrentFolder: (folder: string) => void;
  onEmailSelect?: (context: EmailContext | undefined) => void;
  /** UID of the mail open in the reading pane, so its row can be highlighted */
  selectedUid?: number;
  onRefetchReady?: (refetch: () => void) => void;
  /** Deep-link: UID to select once the matching folder/account list has loaded */
  pendingSelectUid?: number | null;
  pendingSelectFolder?: string;
  pendingSelectAccountId?: string;
  onPendingSelectConsumed?: () => void;
}
