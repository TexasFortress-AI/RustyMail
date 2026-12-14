// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.


import React from 'react';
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

  return (
    <header 
      className="w-full bg-white/70 dark:bg-black/30 backdrop-blur-lg border-b border-border sticky top-0 z-10 shadow-sm"
      data-testid="top-bar"
    >
      <div className="container mx-auto px-4 py-3 flex items-center justify-between gap-4">
        <div className="flex items-center">
          <div className="font-semibold text-xl text-foreground whitespace-nowrap">
            {dashboardConfig.dashboard.title}
          </div>
        </div>

        {searchBox}

        {/* One line at any width: labels drop out on a narrow window, nothing wraps. */}
        <div className="flex items-center space-x-3 min-w-0">
          <AccountSelector onAddAccount={onAddAccount} />

          {mailControlsShown && <ServerPickers place="top-bar" />}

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
