// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { useState, useEffect, useRef } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Account, AccountFormData, AutoConfigResult } from '../../types';
import { accountsApi } from '../api/accounts';
import { useAccount } from '../../contexts/AccountContext';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../../components/ui/dialog';
import { Button } from '../../components/ui/button';
import { Tabs, TabsList, TabsTrigger } from '../../components/ui/tabs';
import { useToast } from '../../components/ui/use-toast';
import { Loader2 } from 'lucide-react';
import { suggestedSmtpHost, withDiscovered, withEmailAddress, discoveredAccountName, microsoftSetupMessage, formFor, asSignInAccount, MICROSOFT_PROVIDER } from './accountFormFill';
import { config as dashboardConfig } from '../config';
import { BasicTab } from './accountForm/BasicTab';
import { ImapTab } from './accountForm/ImapTab';
import { SmtpTab } from './accountForm/SmtpTab';

interface AccountFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  account?: Account | null;
  onSuccess: () => void;
}

export function AccountFormDialog({
  open,
  onOpenChange,
  account,
  onSuccess,
}: AccountFormDialogProps) {
  const { toast } = useToast();
  const queryClient = useQueryClient();
  const { accounts, refreshAccounts } = useAccount();
  const [loading, setLoading] = useState(false);
  const [autoConfiguring, setAutoConfiguring] = useState(false);
  const [validating, setValidating] = useState(false);
  const [validationResult, setValidationResult] = useState<{
    success: boolean;
    message?: string;
  } | null>(null);
  // Set when auto-discovery fills the form; the effect after saveAccount saves.
  const autoSavePending = useRef(false);

  // Usernames follow the email address until the user edits them.
  const applyRecommendedPorts = (emailAddress: string) => {
    setFormData((prev) => withEmailAddress(prev, emailAddress));
  };

  const [formData, setFormData] = useState<AccountFormData>(() => formFor(account));

  const [autoConfigResult, setAutoConfigResult] = useState<AutoConfigResult | null>(null);

  // Shown under the sign-in button when sign-in cannot start yet.
  const [signInNotice, setSignInNotice] = useState<string | null>(null);

  // The form is rebuilt when the dialog opens or switches account. React
  // recommends adjusting state during render for this rather than an effect.
  const [formBuiltFor, setFormBuiltFor] = useState({ account, open });
  if (formBuiltFor.account !== account || formBuiltFor.open !== open) {
    setFormBuiltFor({ account, open });
    setFormData(formFor(account));
    setSignInNotice(null);
    if (!account) {
      setAutoConfigResult(null);
      setValidationResult(null);
    }
  }
  const [oauthLoading, setOauthLoading] = useState(false);

  const handleMicrosoftOAuth = async () => {
    try {
      setOauthLoading(true);
      // Not set up is not an error: say where to set it up, and save nothing.
      const { microsoft } = await accountsApi.getOAuthStatus();
      if (!microsoft) {
        setSignInNotice(microsoftSetupMessage(dashboardConfig.dashboard.microsoftSetupHint));
        setOauthLoading(false);
        return;
      }
      setSignInNotice(null);
      // Asked for first: it fails when the server has no Microsoft sign-in set up, and
      // then nothing should be saved.
      const email = account?.email_address || formData.email_address;
      const { authorization_url } = await accountsApi.getMicrosoftAuthUrl(email);
      // A new account is saved before leaving for Microsoft, without a password: the
      // sign-in gives it its tokens. One left from an unfinished sign-in is reused.
      if (!account && !accounts.some((a) => a.email_address === email)) {
        await accountsApi.createAccount(asSignInAccount(formData, MICROSOFT_PROVIDER));
      }
      window.location.href = authorization_url;
    } catch (error: any) {
      toast({
        title: 'OAuth Error',
        description: error.message || 'Failed to initiate Microsoft sign-in',
        variant: 'destructive',
      });
      setOauthLoading(false);
    }
  };


  const handleAutoConfig = async () => {
    if (!formData.email_address) {
      toast({
        title: 'Email Required',
        description: 'Please enter an email address first',
        variant: 'destructive',
      });
      return;
    }

    try {
      setAutoConfiguring(true);
      const result = await accountsApi.autoConfig(formData.email_address, formData.imap_pass);
      setAutoConfigResult(result);

      // Check if autodiscovery succeeded (new format)
      const hasConfig = result.imap_host && (result.smtp_host || result.smtp_host === '');

      if (hasConfig) {
        // Fills only servers left blank: settings the user typed are kept.
        setFormData((prev) => ({
          ...withDiscovered(prev, result),
          provider_type: result.provider_type || 'Auto-discovered',
          account_name: discoveredAccountName(prev.account_name, prev.email_address),
        }));

        // Save once the discovered settings are in the form. An account that signs in
        // with its provider has no password to save with: its button does the saving.
        autoSavePending.current = !result.supports_oauth;

        toast({
          title: 'Auto-Configuration Successful',
          description: `Found settings for ${result.display_name || 'your email provider'}`,
        });
      } else {
        // Fallback to old format check
        if (result.provider_found) {
          toast({
            title: 'Provider Found',
            description: `Settings for ${result.display_name || result.provider_type} found`,
          });
        } else {
          toast({
            title: 'Provider Not Found',
            description: 'Could not auto-discover email settings. Please configure manually.',
          });
        }
      }
    } catch (error: any) {
      console.error('Auto-config failed:', error);
      toast({
        title: 'Auto-Configuration Failed',
        description: `${error.message || 'Could not auto-discover email settings.'} Enter the IMAP and SMTP server names in their tabs, then save again.`,
        variant: 'destructive',
      });
    } finally {
      setAutoConfiguring(false);
    }
  };

  const handleValidate = async () => {
    if (!account?.id) return;

    try {
      setValidating(true);
      const result = await accountsApi.validateConnection(account.id);
      setValidationResult(result);

      if (result.success) {
        // Invalidate folders query to refetch and show newly created folders (like Outbox)
        queryClient.invalidateQueries({ queryKey: ['folders', account.id] });
        queryClient.invalidateQueries({ queryKey: ['cached-folders', account.id] });
        // Refresh accounts to update connection status indicators across the UI
        await refreshAccounts();

        toast({
          title: 'Connection Successful',
          description: 'Account credentials are valid',
        });
      } else {
        toast({
          title: 'Connection Failed',
          description: result.message || 'Please check your credentials',
          variant: 'destructive',
        });
      }
    } catch (error) {
      console.error('Validation failed:', error);
      setValidationResult({
        success: false,
        message: 'Validation failed',
      });
    } finally {
      setValidating(false);
    }
  };

  // Extract save logic into a separate function
  const saveAccount = async () => {
    // An account without an SMTP server cannot send: never save one silently.
    if (!(formData.smtp_host || '').trim()) {
      const suggestion = suggestedSmtpHost(formData.imap_host);
      toast({
        title: 'SMTP server is empty',
        description: suggestion
          ? `Set it on the SMTP tab (for example ${suggestion}), then save again.`
          : 'Set it on the SMTP tab, then save again.',
        variant: 'destructive',
      });
      return;
    }
    try {
      setLoading(true);

      if (account) {
        // Update existing account
        await accountsApi.updateAccount(account.id, formData);
        toast({
          title: 'Success',
          description: 'Account updated successfully',
        });
      } else {
        // Create new account
        await accountsApi.createAccount(formData);
        toast({
          title: 'Success',
          description: 'Account created successfully',
        });
      }

      onSuccess();
      onOpenChange(false);
    } catch (error: any) {
      console.error('Failed to save account:', error);
      toast({
        title: 'Error',
        description: error.message || 'Failed to save account',
        variant: 'destructive',
      });
    } finally {
      setLoading(false);
    }
  };

  // Auto-save once auto-discovery has filled the form (see handleAutoConfig).
  useEffect(() => {
    if (autoSavePending.current && formData.imap_host) {
      autoSavePending.current = false;
      saveAccount();
    }
  }, [formData]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    // Check basic required fields
    // Password is only required when creating a new account, not when editing
    const missing = [
      !formData.account_name && 'Account Name',
      !formData.email_address && 'Email Address',
      !formData.imap_pass && !account && 'Password',
    ].filter(Boolean);
    if (missing.length > 0) {
      toast({
        title: 'Required Fields Missing',
        description: `Please fill in on the Basic tab: ${missing.join(', ')}`,
        variant: 'destructive',
      });
      return;
    }

    // If IMAP host is not set, try autodiscovery first
    if (!formData.imap_host) {
      toast({
        title: 'Auto-discovering settings...',
        description: 'Please wait while we detect your email server configuration',
      });

      try {
        await handleAutoConfig();
        // Once autodiscovery fills the form, the effect after saveAccount saves it
        return;
      } catch (error) {
        toast({
          title: 'Auto-discovery Failed',
          description: 'Please manually configure IMAP/SMTP settings in the IMAP and SMTP tabs',
          variant: 'destructive',
        });
        return;
      }
    }

    // Proceed with saving the account
    await saveAccount();
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-2xl max-h-[90vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>{account ? 'Edit Account' : 'Add Email Account'}</DialogTitle>
          <DialogDescription>
            {account
              ? 'Update your email account settings'
              : 'Configure your email account to start receiving messages'}
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={handleSubmit}>
          <Tabs defaultValue="basic" className="w-full">
            <TabsList className="grid w-full grid-cols-3">
              <TabsTrigger value="basic">Basic</TabsTrigger>
              <TabsTrigger value="imap">IMAP</TabsTrigger>
              <TabsTrigger value="smtp">SMTP</TabsTrigger>
            </TabsList>

            <BasicTab account={account} formData={formData} setFormData={setFormData} applyRecommendedPorts={applyRecommendedPorts} autoConfigResult={autoConfigResult} autoConfiguring={autoConfiguring} handleAutoConfig={handleAutoConfig} handleMicrosoftOAuth={handleMicrosoftOAuth} oauthLoading={oauthLoading} signInNotice={signInNotice} handleValidate={handleValidate} validating={validating} validationResult={validationResult} />

            <ImapTab account={account} formData={formData} setFormData={setFormData} />

            <SmtpTab account={account} formData={formData} setFormData={setFormData} />
          </Tabs>

          <DialogFooter className="mt-6">
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
            >
              Cancel
            </Button>
            <Button type="submit" disabled={loading}>
              {loading ? (
                <>
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  Saving...
                </>
              ) : (
                'Save Account'
              )}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
