// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The dashboard API client, assembled from its parts in clientParts/.

import { dashboardApi } from './clientParts/dashboardApi';
import { aiApi } from './clientParts/aiApi';
import { jobsApi } from './clientParts/jobsApi';
import { samplerApi } from './clientParts/samplerApi';

export type { SamplerConfig, SamplerConfigInput, PresetCategory } from './clientParts/samplerApi';
export { initEventSource } from './clientParts/eventSource';

export const apiClient = {
  ...dashboardApi,
  ...aiApi,
  ...jobsApi,
  ...samplerApi,
};
