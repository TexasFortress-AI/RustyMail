// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The workbench's own screens: working through the inbox, the two lists that
// fills, and the other apps this one talks to.

import React from 'react';
import { TabsContent } from '@/components/ui/tabs';
import ConnectScreen from '../connections/ConnectScreen';
import FollowUpList from '../process/FollowUpList';
import ProcessScreen from '../process/ProcessScreen';
import { ACCOUNTS_TAB, CONNECT_TAB, PROCESS_TAB, TASKS_TAB, WAITING_TAB } from './dashboardLayout';

const SCREEN = 'flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden';

const WorkbenchScreens: React.FC<{ activeTab: string; onTabChosen: (tab: string) => void }> = ({ activeTab, onTabChosen }) => {
  const openConnect = () => onTabChosen(CONNECT_TAB);
  return (
    <>
      <TabsContent value={PROCESS_TAB} className={SCREEN} data-testid="process-tab-container">
        <ProcessScreen isActive={activeTab === PROCESS_TAB} onAddAccount={() => onTabChosen(ACCOUNTS_TAB)} />
      </TabsContent>
      <TabsContent value={WAITING_TAB} className={SCREEN}>
        <FollowUpList kind="waiting" onConnect={openConnect} />
      </TabsContent>
      <TabsContent value={TASKS_TAB} className={SCREEN}>
        <FollowUpList kind="task" onConnect={openConnect} />
      </TabsContent>
      <TabsContent value={CONNECT_TAB} className={SCREEN}>
        <ConnectScreen />
      </TabsContent>
    </>
  );
};

export default WorkbenchScreens;
