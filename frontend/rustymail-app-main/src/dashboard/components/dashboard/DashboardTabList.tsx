// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The dashboard's tab strip: one equal-width trigger for each tab of the layout.

import React from 'react';
import { TabsList, TabsTrigger } from '@/components/ui/tabs';
import type { DashboardTab } from './dashboardLayout';

// Tailwind only ships class names it can read whole, so each count is spelled out.
const GRID_COLUMNS: Record<number, string> = {
  5: 'grid-cols-5',
  6: 'grid-cols-6',
};

interface DashboardTabListProps {
  tabs: DashboardTab[];
}

const DashboardTabList: React.FC<DashboardTabListProps> = ({ tabs }) => (
  <TabsList className={`grid w-full max-w-3xl ${GRID_COLUMNS[tabs.length]} mb-4`}>
    {tabs.map((tab) => (
      <TabsTrigger key={tab.value} value={tab.value}>
        {tab.label}
      </TabsTrigger>
    ))}
  </TabsList>
);

export default DashboardTabList;
