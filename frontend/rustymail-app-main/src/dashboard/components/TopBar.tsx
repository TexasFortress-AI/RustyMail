// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.


import React from 'react';
import './TopBar.css';
import { Button } from '@/components/ui/button';
import { Sun, Moon, Monitor, LogOut } from 'lucide-react';
import { logOut } from '@/dashboard/api/session';
import { config as dashboardConfig } from '@/dashboard/config';
import { useTheme } from '@/contexts/ThemeContext';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { AccountSelector } from './AccountSelector';
import { showsMailControls } from './accountPresence';
import { configuredServerPickersPlace } from './serverPickersSetting';
import { useSavedModelRestore } from './useSavedModelRestore';
import ServerPickers from './ServerPickers';
import { useAccount } from '@/contexts/AccountContext';

interface TopBarProps {
  onAddAccount?: () => void;
  /** The search box, in the layouts that keep one in the top bar. */
  searchBox?: React.ReactNode;
}

const TopBar: React.FC<TopBarProps> = ({ onAddAccount, searchBox }) => {
  const { theme, setTheme } = useTheme();
  const { accounts, loading: isAccountsLoading } = useAccount();
  const mailControlsShown = showsMailControls(isAccountsLoading, accounts.length, configuredServerPickersPlace);
  useSavedModelRestore();
  // The same dashboard can also open in a browser, which has its own window controls.
  const native = configuredServerPickersPlace === 'models-tab' &&
    !!(window as Window & { webkit?: { messageHandlers?: { mailActions?: unknown } } })
      .webkit?.messageHandlers?.mailActions;

  return (
    <header
      className="w-full bg-white/70 dark:bg-black/30 backdrop-blur-lg border-b border-border sticky top-0 z-10 shadow-sm"
      data-testid="top-bar"
    >
      <div className={native
        ? 'mac-title-row'
        : 'container mx-auto px-4 py-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 lg:flex-nowrap'}>
        <div className="flex items-center">
          <div className="font-semibold text-xl text-foreground whitespace-nowrap" data-mail-title>
            {dashboardConfig.dashboard.title}
          </div>
        </div>

        {searchBox}

        {/* Keep account and Sign out together. The pickers get their own row on narrow windows. */}
        <div className="ml-auto flex min-w-0 max-w-full flex-wrap items-center justify-end gap-x-3 gap-y-2 max-lg:w-full">
          <AccountSelector onAddAccount={onAddAccount} />

          {mailControlsShown && (
            <div className="order-last flex w-full flex-wrap items-center justify-end gap-x-3 gap-y-2 lg:contents">
              <ServerPickers place="top-bar" />
            </div>
          )}

          <Button
            variant="ghost"
            size="icon"
            className="h-8 w-8"
            title="Sign out"
            onClick={async () => {
              await logOut();
              window.location.reload();
            }}
          >
            <LogOut className="h-4 w-4" />
            <span className="sr-only">Sign out</span>
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="h-8 w-8">
                <Sun className="h-4 w-4 rotate-0 scale-100 transition-all dark:-rotate-90 dark:scale-0" />
                <Moon className="absolute h-4 w-4 rotate-90 scale-0 transition-all dark:rotate-0 dark:scale-100" />
                <span className="sr-only">Toggle theme</span>
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onClick={() => setTheme('light')}>
                <Sun className="mr-2 h-4 w-4" />
                <span>Light</span>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => setTheme('dark')}>
                <Moon className="mr-2 h-4 w-4" />
                <span>Dark</span>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => setTheme('system')}>
                <Monitor className="mr-2 h-4 w-4" />
                <span>System</span>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
    </header>
  );
};

export default TopBar;
