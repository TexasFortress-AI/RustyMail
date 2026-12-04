// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Pure formatting helpers for the email list.

import { format } from 'date-fns';

export const formatFileSize = (bytes: number): string => {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${Math.round((bytes / Math.pow(k, i)) * 100) / 100} ${sizes[i]}`;
};

export const formatFolderName = (folder: string): string => {
  // Special case for INBOX
  if (folder === 'INBOX') return 'Inbox';
  // Remove INBOX. prefix if present
  const name = folder.replace('INBOX.', '');
  // Capitalize first letter
  return name.charAt(0).toUpperCase() + name.slice(1);
};

export const formatDate = (dateStr: string | null, internalDateStr: string | null) => {
  const dateToUse = dateStr || internalDateStr;
  if (!dateToUse) return 'No date';
  try {
    return format(new Date(dateToUse), 'MMM d, yyyy HH:mm');
  } catch {
    return dateToUse;
  }
};

export const truncateText = (text: string | null, maxLength: number) => {
  if (!text) return '';
  if (text.length <= maxLength) return text;
  return text.substring(0, maxLength) + '...';
};
