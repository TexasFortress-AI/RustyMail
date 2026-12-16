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
import { Loader2, CheckCircle2, XCircle, Shield } from 'lucide-react';
import { ConnectionStatusIndicator } from '../ConnectionStatusIndicator';
import type { Account, AccountFormData, AutoConfigResult } from '../../../types';

import { GoogleSignIn } from './GoogleSignIn';

interface BasicTabProps {
  account: Account | null | undefined;
  formData: AccountFormData;
  setFormData: React.Dispatch<React.SetStateAction<AccountFormData>>;
  changeEmail: (emailAddress: string) => void;
  autoConfigResult: AutoConfigResult | null;
  autoConfiguring: boolean;
  onEmailBlur: () => void;
  google: boolean;
  handleGoogleOAuth: () => Promise<void>;
  canChooseGoogle: boolean;
  chooseGoogle: () => void;
  microsoft: boolean;
  lookupFailed: boolean;
  retryLookup: () => void;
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
  changeEmail,
  autoConfigResult,
  autoConfiguring,
  onEmailBlur,
  google,
  handleGoogleOAuth,
  canChooseGoogle,
  chooseGoogle,
  microsoft,
  lookupFailed,
  retryLookup,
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
        <Input
          id="email_address"
          type="email"
          autoComplete="email"
          value={formData.email_address}
          onChange={(e) => changeEmail(e.target.value)}
          onBlur={onEmailBlur}
          aria-describedby={account ? undefined : 'mail-settings-status'}
          placeholder="you@example.com"
          required
          disabled={!!account || oauthLoading}
        />
        {!account && (
          <div id="mail-settings-status" role="status" className="flex items-center gap-2 text-sm text-muted-foreground">
            {google ? (
              <><CheckCircle2 className="h-4 w-4" aria-hidden /> Gmail or Google Workspace</>
            ) : autoConfiguring ? (
              <><Loader2 aria-hidden className="h-4 w-4 animate-spin" /> Finding mail settings…</>
            ) : lookupFailed || (autoConfigResult && !autoConfigResult.imap_host) ? (
              <>
                <span>Enter settings in IMAP and SMTP or</span>
                <button type="button" className="underline text-foreground" onClick={retryLookup}>retry lookup</button>
              </>
            ) : autoConfigResult ? (
              <>
                <CheckCircle2 aria-hidden className="h-4 w-4" />
                {microsoft ? 'Microsoft account detected.' : autoConfigResult.smtp_host
                  ? 'Mail settings found. Review them in IMAP and SMTP.'
                  : 'Incoming settings found. Enter the outgoing server in SMTP.'}
              </>
            ) : (
              'We’ll look up mail settings using your email domain.'
            )}
          </div>
        )}
      </div>

      {canChooseGoogle && (
        <button type="button" className="text-sm underline underline-offset-4" onClick={chooseGoogle}>
          Use Google Workspace for this address
        </button>
      )}
      {google && (
        <GoogleSignIn
          draft={{email: formData.email_address.trim(), name: formData.account_name || formData.email_address.trim(),
            isDefault: !!formData.is_default, editing: !!account}}
          busy={oauthLoading}
          signIn={handleGoogleOAuth}
          notice={notice}
        />
      )}

      {microsoft && (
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
              Sign in on Microsoft’s page. Local Mail won’t store your Microsoft password.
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
          disabled={oauthLoading}
          placeholder="Personal Gmail"
          required
        />
      </div>

      {!microsoft && !google && (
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
      )}

      <div className="flex items-center space-x-2">
        <Switch
          id="is_default"
          disabled={oauthLoading}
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
