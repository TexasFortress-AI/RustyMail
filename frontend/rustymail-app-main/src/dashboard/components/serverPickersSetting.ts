// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { serverPickersPlace } from './accountPresence';

// Where this build keeps the adapter, AI provider and model pickers. Decided once
// at build time from VITE_TOP_BAR_MAIL_ONLY, the way config.ts reads VITE_APP_TITLE.
export const configuredServerPickersPlace = serverPickersPlace(
  import.meta.env.VITE_TOP_BAR_MAIL_ONLY
);
