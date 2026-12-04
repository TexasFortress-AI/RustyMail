// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The modal that previews the selected email, with its attachments.

import React from 'react';
import { Button } from '../../../components/ui/button';
import { RefreshCw, X, Paperclip, Download } from 'lucide-react';
import type { Account, AttachmentInfo } from '../../../types';
import { sanitizeEmailHtml } from '../../utils/sanitizeEmailHtml';
import { formatDate, formatFileSize } from './format';
import type { Email, EmailContext } from './types';

interface EmailPreviewModalProps {
  selectedEmail: Email;
  setSelectedEmail: (email: Email | null) => void;
  onEmailSelect?: (context: EmailContext | undefined) => void;
  currentAccount: Account | null;
  loadingAttachments: boolean;
  attachments: AttachmentInfo[];
  currentMessageId: string;
  downloadAttachment: (messageId: string, filename: string) => void;
}

export const EmailPreviewModal: React.FC<EmailPreviewModalProps> = ({
  selectedEmail,
  setSelectedEmail,
  onEmailSelect,
  currentAccount,
  loadingAttachments,
  attachments,
  currentMessageId,
  downloadAttachment,
}) => {
  return (
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4">
      <div
        className="bg-card text-card-foreground rounded-lg p-6 max-w-2xl w-full max-h-[80vh] overflow-y-auto relative border shadow-lg"
        role="dialog"
        aria-modal="true"
        aria-label={selectedEmail.subject || 'Email preview'}
      >
        <button
          onClick={() => {
            setSelectedEmail(null);
            onEmailSelect?.(undefined);
          }}
          className="absolute top-4 right-4 p-1 hover:bg-muted rounded-full transition-colors"
          aria-label="Close"
        >
          <X className="h-5 w-5 text-muted-foreground" />
        </button>

        <div className="mb-4 pr-8">
          <h3 className="text-lg font-semibold text-foreground">
            {selectedEmail.subject || '(No subject)'}
          </h3>
          <p className="text-sm text-muted-foreground">
            From: {selectedEmail.from_name || selectedEmail.from_address || 'Unknown'}
          </p>
          <p className="text-sm text-muted-foreground">
            Date: {formatDate(selectedEmail.date, selectedEmail.internal_date)}
          </p>
        </div>
        {selectedEmail.body_html ? (
          <div
            className="email-html-content mb-4"
            dangerouslySetInnerHTML={{
              __html: sanitizeEmailHtml(selectedEmail.body_html, {
                showImages: false,
                messageId: selectedEmail.message_id || undefined,
                accountId: currentAccount?.id,
              }),
            }}
          />
        ) : (
          <div className="mb-4 whitespace-pre-wrap text-foreground">
            {selectedEmail.body_text || 'No content'}
          </div>
        )}

        {loadingAttachments ? (
          <div className="mb-4 flex items-center gap-2 text-sm text-muted-foreground">
            <RefreshCw className="h-4 w-4 animate-spin" />
            Loading attachments...
          </div>
        ) : attachments.length > 0 ? (
          <div className="mb-4">
            <h4 className="text-sm font-semibold mb-2 flex items-center gap-2">
              <Paperclip className="h-4 w-4" />
              Attachments ({attachments.length})
            </h4>
            <div className="space-y-2">
              {attachments.map((attachment, index) => (
                <div
                  key={index}
                  className="flex items-center justify-between p-2 bg-muted/50 rounded border"
                >
                  <div className="flex items-center gap-2 flex-1 min-w-0">
                    <Paperclip className="h-4 w-4 text-muted-foreground flex-shrink-0" />
                    <div className="flex-1 min-w-0">
                      <div className="text-sm font-medium truncate">
                        {attachment.filename}
                      </div>
                      <div className="text-xs text-muted-foreground">
                        {formatFileSize(attachment.size_bytes)}
                        {attachment.content_type && ` • ${attachment.content_type}`}
                      </div>
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => downloadAttachment(currentMessageId, attachment.filename)}
                  >
                    <Download className="h-4 w-4" />
                  </Button>
                </div>
              ))}
            </div>
          </div>
        ) : null}

        <Button onClick={() => {
          setSelectedEmail(null);
          onEmailSelect?.(undefined);
        }}>Close</Button>
      </div>
    </div>
  );
};
