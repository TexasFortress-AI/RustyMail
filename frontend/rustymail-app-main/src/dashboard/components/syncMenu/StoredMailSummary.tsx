// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { formatFolderName } from '../emailList/format';
import { storedMailLines } from './storedMail';
import { useStoredMail } from './useStoredMail';

interface StoredMailSummaryProps {
  accountId: string | undefined;
  folder: string;
}

/** The sync menu's lines about the mail stored on this computer: emails held and disk space. */
export function StoredMailSummary({ accountId, folder }: StoredMailSummaryProps) {
  const { data, isError } = useStoredMail(accountId, folder);

  return (
    <div className="px-2 pb-1.5 text-xs text-muted-foreground" data-stored-mail>
      <div>Stored on this Mac</div>
      {data &&
        storedMailLines(data, formatFolderName(folder)).map((line) => (
          <div key={line.label} className="flex justify-between gap-2 pl-2">
            <span className="truncate">{line.label}</span>
            <span className="whitespace-nowrap text-foreground">{line.value}</span>
          </div>
        ))}
      {!data && <div className="pl-2">{isError ? 'Could not be read' : 'Counting…'}</div>}
    </div>
  );
}
