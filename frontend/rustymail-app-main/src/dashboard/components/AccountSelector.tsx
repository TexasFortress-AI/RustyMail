// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useAccount } from '../../contexts/AccountContext';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../../components/ui/dropdown-menu';
import { Button } from '../../components/ui/button';
import { Badge } from '../../components/ui/badge';
import { ChevronDown, Mail, Check, Plus } from 'lucide-react';
import { accountBoxState } from './accountPresence';

interface AccountSelectorProps {
  onAddAccount?: () => void;
}

export function AccountSelector({ onAddAccount }: AccountSelectorProps) {
  const { currentAccount, accounts, switchAccount, loading } = useAccount();
  const boxState = accountBoxState(loading, currentAccount !== null);

  if (boxState === 'loading') {
    return (
      <Button variant="outline" className="h-8" disabled>
        <Mail className="mr-2 h-4 w-4" />
        Loading...
      </Button>
    );
  }

  if (boxState === 'none' || !currentAccount) {
    return (
      <Button variant="outline" className="h-8" onClick={onAddAccount} disabled={!onAddAccount} data-testid="no-account-button">
        <Plus className="mr-2 h-4 w-4" />
        No account yet
      </Button>
    );
  }

  const activeAccounts = accounts.filter((a) => a.is_active);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="outline" className="h-8 min-w-[160px] max-w-[300px] shrink justify-between" title={currentAccount.account_name}>
          <div className="flex items-center min-w-0">
            <Mail className="mr-2 h-4 w-4 shrink-0" />
            <span className="truncate">{currentAccount.account_name}</span>
          </div>
          <ChevronDown className="ml-2 h-4 w-4 shrink-0 opacity-50" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-[250px]">
        <DropdownMenuLabel>Email Accounts</DropdownMenuLabel>
        <DropdownMenuSeparator />
        {activeAccounts.length === 0 ? (
          <DropdownMenuItem disabled>
            <span className="text-sm text-muted-foreground">No active accounts</span>
          </DropdownMenuItem>
        ) : (
          activeAccounts.map((account) => (
            <DropdownMenuItem
              key={account.id}
              onClick={() => switchAccount(account.id)}
              className="cursor-pointer"
            >
              <div className="flex items-center justify-between w-full">
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-medium truncate">{account.account_name}</span>
                    {account.is_default && (
                      <Badge variant="secondary" className="text-xs">
                        Default
                      </Badge>
                    )}
                  </div>
                  <span className="text-xs text-muted-foreground truncate block">
                    {account.email_address}
                  </span>
                </div>
                {currentAccount.id === account.id && (
                  <Check className="ml-2 h-4 w-4 text-primary" />
                )}
              </div>
            </DropdownMenuItem>
          ))
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
