// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useMemo } from 'react';
import { NOT_IN_A_LIST, type EmailContext } from './types';

/**
 * One mail for the reading pane to show, picked by a screen that has no mail
 * list of its own. The same object is handed over until the mail changes: the
 * pane reads the mail again whenever it is handed a new one, so an object made
 * afresh on every render would have it asking the server on every render.
 */
export function useShownMail(uid: number | undefined, messageId: string | null | undefined): EmailContext | undefined {
  return useMemo(
    () => (uid === undefined ? undefined : { uid, message_id: messageId ?? null, index: NOT_IN_A_LIST }),
    [uid, messageId]
  );
}
