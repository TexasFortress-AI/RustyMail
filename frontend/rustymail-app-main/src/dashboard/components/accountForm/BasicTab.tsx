// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The Basic tab: name, email, password or Microsoft sign-in, auto-configure and connection test.

import React from 'react';
import { Button } from '../../../components/ui/button';
import { Input } from '../../../components/ui/input';
import { Label } from '../../../components/ui/label';
import { Switch } from '../../../components/ui/switch';
import { TabsContent } from '../../../components/ui/tabs';
import { Badge } from '../../../components/ui/badge';
import { Loader2, Wand2, CheckCircle2, XCircle, Shield } from 'lucide-react';
import { ConnectionStatusIndicator } from '../ConnectionStatusIndicator';
import type { Account, AccountFormData, AutoConfigResult } from '../../../types';

interface BasicTabProps {
  account: Account | null | undefined;
  formData: AccountFormData;
  setFormData: React.Dispatch<React.SetStateAction<AccountFormData>>;
  applyRecommendedPorts: (emailAddress: string) => void;
  autoConfigResult: AutoConfigResult | null;
  autoConfiguring: boolean;
  handleAutoConfig: () => Promise<void>;
  handleMicrosoftOAuth: () => Promise<void>;
  oauthLoading: boolean;
  signInNotice: string | null;
  handleValidate: () => Promise<void>;
  validating: boolean;
  validationResult: { success: boolean; message?: string } | null;
}

export const BasicTab: React.FC<BasicTabProps> = ({
  account,
  formData,
  setFormData,
  applyRecommendedPorts,
  autoConfigResult,
  autoConfiguring,
  handleAutoConfig,
  handleMicrosoftOAuth,
  oauthLoading,
  signInNotice,
  handleValidate,
  validating,
  validationResult,
}) => {
  // Takes the place of the help text under a sign-in button that cannot start yet.
  const notice = signInNotice && (
    <p className="text-sm text-amber-600 dark:text-amber-400 text-center" role="status" data-testid="sign-in-notice">
      {signInNotice}
    </p>
  );

  return (
    <TabsContent value="basic" className="space-y-4">
      <div className="space-y-2">
        <Label htmlFor="email_address">Email Address *</Label>
        <div className="flex space-x-2">
          <Input
            id="email_address"
            type="email"
            value={formData.email_address}
            onChange={(e) => applyRecommendedPorts(e.target.value)}
            placeholder="you@example.com"
            required
            disabled={!!account}
          />
          {!account && (
            <Button
              type="button"
              variant="outline"
              onClick={handleAutoConfig}
              disabled={autoConfiguring || !formData.email_address}
            >
              {autoConfiguring ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Wand2 className="h-4 w-4" />
              )}
            </Button>
          )}
        </div>
        {autoConfigResult && (
          <div className="text-sm">
            {autoConfigResult.provider_found ? (
              <Badge variant="default" className="gap-1">
                <CheckCircle2 className="h-3 w-3" />
                {autoConfigResult.display_name}
              </Badge>
            ) : (
              <Badge variant="secondary" className="gap-1">
                <XCircle className="h-3 w-3" />
                Manual configuration required
              </Badge>
            )}
          </div>
        )}
      </div>

      {autoConfigResult?.supports_oauth && autoConfigResult?.oauth_provider === 'microsoft' && (
        <div className="space-y-2">
          <Button
            type="button"
            onClick={handleMicrosoftOAuth}
            disabled={oauthLoading}
            className="w-full"
            style={{ backgroundColor: '#0078D4', color: 'white' }}
          >
            {oauthLoading ? (
              <Loader2 className="mr-2 h-4 w-4 animate-spin" />
            ) : (
              <Shield className="mr-2 h-4 w-4" />
            )}
            Sign in with Microsoft
          </Button>
          {notice || (
            <p className="text-xs text-muted-foreground text-center">
              Microsoft no longer accepts a password for mail. Sign in on its page instead,
              and leave the password below empty: none is stored.
            </p>
          )}
        </div>
      )}

      <div className="space-y-2">
        <Label htmlFor="account_name">Account Name *</Label>
        <Input
          id="account_name"
          value={formData.account_name}
          onChange={(e) =>
            setFormData({ ...formData, account_name: e.target.value })
          }
          placeholder="Personal Gmail"
          required
        />
      </div>

      <div className="space-y-2">
        <Label htmlFor="password">Password *</Label>
        <Input
          id="password"
          type="password"
          value={formData.imap_pass}
          onChange={(e) =>
            setFormData({ ...formData, imap_pass: e.target.value, smtp_pass: e.target.value })
          }
          placeholder="Enter your email password"
          required={!account}
        />
        <p className="text-xs text-muted-foreground">
          Used for both IMAP and SMTP authentication
        </p>
      </div>

      <div className="flex items-center space-x-2">
        <Switch
          id="is_default"
          checked={formData.is_default}
          onCheckedChange={(checked) =>
            setFormData({ ...formData, is_default: checked })
          }
        />
        <Label htmlFor="is_default">Set as default account</Label>
      </div>

      {account?.connection_status && (
        <div className="space-y-2">
          <Label>Connection Status</Label>
          <div className="flex gap-2">
            <ConnectionStatusIndicator
              label="IMAP"
              attempt={account.connection_status.imap}
            />
            {account.smtp_host && (
              <ConnectionStatusIndicator
                label="SMTP"
                attempt={account.connection_status.smtp}
              />
            )}
          </div>
        </div>
      )}

      {account?.oauth_provider === 'microsoft' && (
        <div className="space-y-2">
          <Button
            type="button"
            onClick={handleMicrosoftOAuth}
            disabled={oauthLoading}
            className="w-full"
            style={{ backgroundColor: '#0078D4', color: 'white' }}
          >
            {oauthLoading ? (
              <Loader2 className="mr-2 h-4 w-4 animate-spin" />
            ) : (
              <Shield className="mr-2 h-4 w-4" />
            )}
            Authorize Microsoft 365
          </Button>
          {notice || (
            <p className="text-xs text-muted-foreground text-center">
              Sign in with Microsoft to authorize IMAP access
            </p>
          )}
        </div>
      )}

      {account && (
        <div className="space-y-2">
          <Button
            type="button"
            variant="outline"
            onClick={handleValidate}
            disabled={validating}
            className="w-full"
          >
            {validating ? (
              <>
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                Testing Connection...
              </>
            ) : (
              'Test Connection'
            )}
          </Button>
          {validationResult && (
            <div className="text-sm">
              {validationResult.success ? (
                <Badge variant="default" className="gap-1">
                  <CheckCircle2 className="h-3 w-3" />
                  Connection successful
                </Badge>
              ) : (
                <Badge variant="destructive" className="gap-1">
                  <XCircle className="h-3 w-3" />
                  {validationResult.message}
                </Badge>
              )}
            </div>
          )}
        </div>
      )}
    </TabsContent>
  );
};
