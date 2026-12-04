// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The selected email's attachments, keyed to that email so a late reply for another is never shown.

import { useState, useEffect } from 'react';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import type { Account, AttachmentInfo, ListAttachmentsResponse } from '../../../types';
import type { Email } from './types';

interface UseSelectedEmailAttachmentsArgs {
  selectedEmail: Email | null;
  currentAccount: Account | null;
  currentFolder: string;
}

export function useSelectedEmailAttachments({
  selectedEmail,
  currentAccount,
  currentFolder,
}: UseSelectedEmailAttachmentsArgs) {
  // The selected email's attachments, tagged with the email they belong to:
  // a reply for an email no longer selected is never shown.
  const [attachmentResult, setAttachmentResult] = useState<{
    key: string;
    attachments: AttachmentInfo[];
    messageId: string;
  } | null>(null);

  // Attachments for the selected email. With none selected, none show.
  const attachmentsKey =
    selectedEmail && currentAccount
      ? `${currentAccount.id}|${currentFolder}|${selectedEmail.uid}`
      : null;
  const attachmentsLoaded = attachmentResult !== null && attachmentResult.key === attachmentsKey;
  const attachments = attachmentsLoaded ? attachmentResult.attachments : [];
  const currentMessageId = attachmentsLoaded ? attachmentResult.messageId : '';
  const loadingAttachments = attachmentsKey !== null && !attachmentsLoaded;

  // Fetch them when the selection changes; state changes only in the
  // callbacks, and a reply for an earlier selection is ignored.
  useEffect(() => {
    if (!attachmentsKey || !currentAccount || !selectedEmail) return;
    let ignore = false;
    const show = (found: AttachmentInfo[], messageId: string) => {
      if (!ignore) setAttachmentResult({ key: attachmentsKey, attachments: found, messageId });
    };
    authFetch(
      `${API_BASE_URL}/dashboard/attachments/list?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&uid=${selectedEmail.uid}`
    )
      .then(async (response) => {
        if (!response.ok) {
          console.error('Failed to fetch attachments');
          show([], '');
          return;
        }
        const data: ListAttachmentsResponse = await response.json();
        show(data.attachments, data.message_id);
      })
      .catch((error) => {
        console.error('Error fetching attachments:', error);
        show([], '');
      });
    return () => {
      ignore = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attachmentsKey]);

  return {
    attachments,
    currentMessageId,
    loadingAttachments,
  };
}
