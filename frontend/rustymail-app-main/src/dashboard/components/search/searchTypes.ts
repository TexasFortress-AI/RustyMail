// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the search route answers (GET /api/dashboard/search and /search/person).

// A run of text that is, or is not, a matched word.
export interface TextPart {
  text: string;
  hit: boolean;
}

export interface MailHit {
  id: number;
  uid: number;
  account_id: string;
  folder: string;
  message_id: string | null;
  subject: TextPart[];
  from_name: string | null;
  from_address: string | null;
  date: string | null;
  has_attachments: boolean;
  attachment_names: string[];
  snippet: TextPart[];
}

// The matching mails of one conversation, represented by the best of them.
export interface Conversation {
  key: string;
  matching_mails: number;
  top: MailHit;
}

export interface MailSearchResults {
  terms: string[];
  is_question: boolean;
  total_mails: number;
  truncated: boolean;
  conversations: Conversation[];
  // Emails the server has not indexed yet.
  pending_index: number;
}

// A model's answer to a question, from the mails it was shown.
export interface MailAnswer {
  answer: string;
  // The mails shown; a mail's number is its place here, from 1.
  sources: MailHit[];
  // The numbers the answer cites.
  cited: number[];
}

export interface PersonFolder {
  account_id: string;
  folder: string;
  mails: number;
}

export interface PersonSummary {
  address: string;
  name: string | null;
  mails_from: number;
  mails_to: number;
  first: string | null;
  latest: string | null;
  folders: PersonFolder[];
}

// The filter chips under the search box.
export interface SearchFilters {
  // An email address, or '' for anyone.
  person: string;
  // Only mail of the last so many days, or null for any time.
  sinceDays: number | null;
  hasAttachment: boolean;
  // A folder and everything under it, or '' for any folder.
  folder: string;
}
