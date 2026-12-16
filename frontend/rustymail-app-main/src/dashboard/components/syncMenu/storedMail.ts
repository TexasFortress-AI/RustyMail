// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the sync menu says about the mail stored on this computer: how many emails,
// and how much disk space. Pure wording, so it can be tested without a browser.

/** What `GET /dashboard/sync/storage` answers. */
export interface StoredMail {
  folder: string;
  folder_emails: number;
  account_emails: number;
  disk_bytes: number;
  disk_scope: string;
}

export interface StoredMailLine {
  label: string;
  value: string;
}

// Sizes count in thousands, as Finder does, so the figure matches what the owner sees
// when they look at the folder themselves.
const BYTES_PER_STEP = 1000;
const SIZE_UNITS = ['KB', 'MB', 'GB', 'TB'];
// "1.2 GB" and "12.4 MB" keep one decimal; "340 MB" does not need one.
const ONE_DECIMAL_BELOW = 100;
// The server's word for a disk figure that covers every account's mail.
const DISK_SCOPE_ALL_ACCOUNTS = 'all_accounts';

const roundedForDisplay = (value: number, unitIndex: number): number => {
  const decimals = unitIndex > 0 && value < ONE_DECIMAL_BELOW ? 1 : 0;
  const factor = 10 ** decimals;
  return Math.round(value * factor) / factor;
};

/** A size on disk the way a person reads it: "340 KB", "12.4 MB", "1.2 GB". */
export function formatDiskSize(bytes: number, locale?: string): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return `0 ${SIZE_UNITS[0]}`;

  let value = bytes / BYTES_PER_STEP;
  let unitIndex = 0;
  while (roundedForDisplay(value, unitIndex) >= BYTES_PER_STEP && unitIndex < SIZE_UNITS.length - 1) {
    value /= BYTES_PER_STEP;
    unitIndex += 1;
  }

  // Something that takes space never reads as nothing.
  const shown = Math.max(roundedForDisplay(value, unitIndex), unitIndex === 0 ? 1 : 0);
  return `${shown.toLocaleString(locale)} ${SIZE_UNITS[unitIndex]}`;
}

/** A number of emails with thousands separators: "1 email", "1,600 emails". */
export function formatEmailCount(count: number, locale?: string): string {
  return `${count.toLocaleString(locale)} ${count === 1 ? 'email' : 'emails'}`;
}

/** Names what the disk figure covers, so a total for every account is not read as one account's. */
export function diskSpaceLabel(diskScope: string): string {
  return diskScope === DISK_SCOPE_ALL_ACCOUNTS ? 'Disk space (all accounts)' : 'Disk space';
}

/** The lines the sync menu shows under "Last synced". */
export function storedMailLines(stored: StoredMail, folderLabel: string, locale?: string): StoredMailLine[] {
  return [
    { label: folderLabel, value: formatEmailCount(stored.folder_emails, locale) },
    { label: 'This account', value: formatEmailCount(stored.account_emails, locale) },
    { label: diskSpaceLabel(stored.disk_scope), value: formatDiskSize(stored.disk_bytes, locale) },
  ];
}
