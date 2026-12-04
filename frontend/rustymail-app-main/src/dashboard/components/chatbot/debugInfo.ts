// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the debug panel shows about the last chatbot request.

import type { ChatbotQuery, ChatbotResponse } from '@/types';

export interface DebugInfo {
  request: ChatbotQuery;
  response: ChatbotResponse | null;
  timestamp: string;
  error?: string;
}
