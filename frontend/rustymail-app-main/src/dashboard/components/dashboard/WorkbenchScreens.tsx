// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The workbench's own screens: working through the inbox, the two lists that
// fills, and the other apps this one talks to.

import React, { useState } from 'react';
import { useSearchParams } from 'react-router';
import { TabsContent } from '@/components/ui/tabs';
import ConnectScreen from '../connections/ConnectScreen';
import EntryDialog from '../process/EntryDialog';
import FollowUpList from '../process/FollowUpList';
import ProcessScreen from '../process/ProcessScreen';
import { ENTRY_PARAM, entryFromParam } from '../process/entryLink';
import { ACCOUNTS_TAB, CONNECT_TAB, PROCESS_TAB, TASKS_TAB, WAITING_TAB } from './dashboardLayout';

const SCREEN = 'flex-1 flex flex-col min-h-0 mt-0 data-[state=inactive]:hidden';

const WorkbenchScreens: React.FC<{ activeTab: string; onTabChosen: (tab: string) => void }> = ({ activeTab, onTabChosen }) => {
  const openConnect = () => onTabChosen(CONNECT_TAB);
  // A link to an entry (?entry=7) opens it; so does choosing one in a list.
  const [searchParams, setSearchParams] = useSearchParams();
  const [openEntry, setOpenEntry] = useState(() => entryFromParam(searchParams.get(ENTRY_PARAM)));
  const closeEntry = () => {
    setOpenEntry(null);
    // The link has done its work: a reload should not open the entry again.
    if (searchParams.has(ENTRY_PARAM)) {
      const rest = new URLSearchParams(searchParams);
      rest.delete(ENTRY_PARAM);
      setSearchParams(rest, { replace: true });
    }
  };
  return (
    <>
      <EntryDialog entryId={openEntry} onClose={closeEntry} />
      <TabsContent value={PROCESS_TAB} className={SCREEN} data-testid="process-tab-container">
        <ProcessScreen isActive={activeTab === PROCESS_TAB} onAddAccount={() => onTabChosen(ACCOUNTS_TAB)} />
      </TabsContent>
      <TabsContent value={WAITING_TAB} className={SCREEN}>
        <FollowUpList kind="waiting" onConnect={openConnect} onOpenEntry={setOpenEntry} />
      </TabsContent>
      <TabsContent value={TASKS_TAB} className={SCREEN}>
        <FollowUpList kind="task" onConnect={openConnect} onOpenEntry={setOpenEntry} />
      </TabsContent>
      <TabsContent value={CONNECT_TAB} className={SCREEN}>
        <ConnectScreen />
      </TabsContent>
    </>
  );
};

export default WorkbenchScreens;
