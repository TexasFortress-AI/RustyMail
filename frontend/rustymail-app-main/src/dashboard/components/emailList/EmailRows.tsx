// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The rows of the email list, with their move and delete buttons.

import React from 'react';
import { Paperclip, Trash2, FolderOpen } from 'lucide-react';
import { formatDate, listDate, truncateText } from './format';
import { emailRowClassName, ROW_BUTTONS_CLASS_NAME, ROW_BUTTON_FOCUS_CLASS_NAME } from './rowSelection';
import { NOT_IN_A_LIST, type Email, type EmailContext } from './types';
import type { Group, Rules, Section } from './inbox';
import { FocusGroup, SenderMenu } from './InboxViews';

// The preview line is cut to the row's width by CSS; this only keeps a long mail's
// whole text out of the page.
const PREVIEW_MAX_CHARS = 200;

interface EmailRowsProps {
  focus?: {
    sections: Section[];
    rules: Rules;
    filtering: boolean;
    setRule: (key: string, group?: Group) => void;
    go: (group: Group, page: number) => void;
  };
  filteredEmails: Email[];
  currentPage: number;
  pageSize: number;
  /** UID of the mail open in the reading pane; its row stays highlighted. */
  selectedUid?: number;
  onEmailSelect?: (context: EmailContext | undefined) => void;
  setSelectedEmail: (email: Email | null) => void;
  currentFolder: string;
  handleMoveClick: (email: Email, event: React.MouseEvent) => void;
  handleDeleteEmail: (email: Email, event: React.MouseEvent) => void;
}

export const EmailRows: React.FC<EmailRowsProps> = ({
  focus,
  filteredEmails,
  currentPage,
  pageSize,
  selectedUid,
  onEmailSelect,
  setSelectedEmail,
  currentFolder,
  handleMoveClick,
  handleDeleteEmail,
}) => {
  const renderRows = (emails: Email[]) => emails.map((email, arrayIndex) => {
    const offset = (currentPage - 1) * pageSize;
    const emailIndex = focus ? NOT_IN_A_LIST : offset + arrayIndex;
    const isSelected = email.uid === selectedUid;
    return (
    // One click shows the mail in the reading pane; a double click opens its preview.
    <div
      key={email.id}
      className={emailRowClassName(isSelected)}
      aria-current={isSelected ? 'true' : undefined}
      onClick={() => onEmailSelect?.({ uid: email.uid, message_id: email.message_id, index: emailIndex })}
      onDoubleClick={() => setSelectedEmail(email)}
    >
      {/* Line 1: who and when. The sender gives way to the date, which never wraps. */}
      <div className="flex items-center gap-2">
        {email.flags.includes('Seen') ? null : (
          <span className="h-2 w-2 rounded-full bg-primary flex-shrink-0" role="img" aria-label="Unread" title="Unread" />
        )}
        <span className="flex-1 min-w-0 truncate text-sm font-semibold">
          {(currentFolder === 'INBOX.Sent' || currentFolder === 'INBOX.Outbox' || currentFolder === 'INBOX.Drafts')
            ? (email.to_addresses && email.to_addresses.length > 0
                ? email.to_addresses.join(', ')
                : 'No recipients')
            : (email.from_name || email.from_address || 'Unknown sender')}
        </span>
        <span className="flex-shrink-0 whitespace-nowrap text-xs text-muted-foreground" title={formatDate(email.date, email.internal_date)}>
          {listDate(email.date, email.internal_date)}
        </span>
      </div>
      {/* Line 2: the subject, with the row's buttons at its end while the mouse is over the row
          or the keyboard is on one of them. relative keeps the clipped buttons inside their row. */}
      <div className="relative flex items-center gap-1 h-5">
        {email.has_attachments && (
          <Paperclip className="h-3 w-3 text-muted-foreground flex-shrink-0" />
        )}
        <span className="flex-1 min-w-0 truncate text-sm">{email.subject || '(No subject)'}</span>
        <span className={ROW_BUTTONS_CLASS_NAME}>
          {focus && email.sender_key && (
            <SenderMenu rule={focus.rules[email.sender_key]} setRule={group => focus.setRule(email.sender_key!, group)} />
          )}
          <button
            onClick={(e) => handleMoveClick(email, e)}
            className={`hover:bg-blue-500/10 p-0.5 rounded ${ROW_BUTTON_FOCUS_CLASS_NAME}`}
            title="Move to folder"
          >
            <FolderOpen className="h-4 w-4 text-blue-600 dark:text-blue-400" />
          </button>
          <button
            onClick={(e) => handleDeleteEmail(email, e)}
            className={`hover:bg-red-500/10 p-0.5 rounded ${ROW_BUTTON_FOCUS_CLASS_NAME}`}
            title="Delete email"
          >
            <Trash2 className="h-4 w-4 text-red-600 dark:text-red-400" />
          </button>
        </span>
      </div>
      {/* Line 3: one line of the mail's text, cut off with an ellipsis. */}
      {email.body_text && (
        <div className="truncate text-xs text-muted-foreground">
          {truncateText(email.body_text, PREVIEW_MAX_CHARS)}
        </div>
      )}
    </div>
    );
  });

  return (
    <div className="flex-1 overflow-y-auto min-h-0">
      {focus ? focus.sections.map(section => (
        <FocusGroup key={section.group + String(focus.filtering)} section={section} filtering={focus.filtering}
          go={page => focus.go(section.group, page)}>
          {renderRows(section.emails)}
        </FocusGroup>
      )) : renderRows(filteredEmails)}
    </div>
  );
};
