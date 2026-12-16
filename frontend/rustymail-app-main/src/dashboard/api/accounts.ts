// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { Account, AutoConfigResult, AccountFormData } from '../../types';
import config from '../config';
import { authFetch } from './authFetch';

const API_BASE = `${config.api.baseUrl}/dashboard`;

const headers = {
  'Content-Type': 'application/json',
};

function retrySeconds(response: Response) {
  const seconds = Number(response.headers.get('Retry-After'));
  return Number.isSafeInteger(seconds) && seconds > 0 ? seconds : 60;
}

function busyMessage(seconds: number) {
  return seconds < 60
    ? 'Local Mail is busy. Try signing in again in ' + seconds + ' seconds.'
    : 'Local Mail is busy. Try signing in again in ' + Math.ceil(seconds / 60) + ' min.';
}

export const accountsApi = {
  // The existing endpoint requires address syntax and may forward it to a
  // provider. Use a fixed local part so discovery reveals only the domain.
  async autoConfig(domain: string, signal: AbortSignal): Promise<AutoConfigResult> {
    const response = await authFetch(`${API_BASE}/accounts/auto-config`, {
      method: 'POST',
      headers,
      signal,
      body: JSON.stringify({ email_address: `autoconfig@${domain}` }),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText }));
      throw new Error(error.error || `Auto-config failed: ${response.statusText}`);
    }

    const result = await response.json();
    return result.config || result;
  },

  // List all accounts
  async listAccounts(): Promise<Account[]> {
    const response = await authFetch(`${API_BASE}/accounts`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      throw new Error(`Failed to fetch accounts: ${response.statusText}`);
    }

    const data = await response.json();
    return data.accounts || data;
  },

  // Get default account
  async getDefaultAccount(): Promise<Account | null> {
    const response = await authFetch(`${API_BASE}/accounts/default`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      if (response.status === 404) {
        return null;
      }
      throw new Error(`Failed to fetch default account: ${response.statusText}`);
    }

    return response.json();
  },

  // Get account by ID
  async getAccount(id: string): Promise<Account> {
    const response = await authFetch(`${API_BASE}/accounts/${id}`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      throw new Error(`Failed to fetch account: ${response.statusText}`);
    }

    return response.json();
  },

  // Create new account
  async createAccount(data: AccountFormData): Promise<{ id: string }> {
    const response = await authFetch(`${API_BASE}/accounts`, {
      method: 'POST',
      headers,
      body: JSON.stringify(data),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({ message: response.statusText }));
      throw new Error(error.message || error.error || 'Failed to create account');
    }

    return response.json();
  },

  // Update account
  async updateAccount(id: string, data: Partial<AccountFormData>): Promise<void> {
    const response = await authFetch(`${API_BASE}/accounts/${id}`, {
      method: 'PUT',
      headers,
      body: JSON.stringify(data),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({ message: response.statusText }));
      throw new Error(error.message || error.error || 'Failed to update account');
    }
  },

  // Delete account
  async deleteAccount(id: string): Promise<void> {
    const response = await authFetch(`${API_BASE}/accounts/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers,
    });

    if (!response.ok) {
      if (response.status === 409) {
        const result = await response.json();
        throw new Error(result.error);
      }
      throw new Error('Removal didn’t finish. Retry or restart Local Mail to resume cleanup.');
    }
  },

  // Set as default account
  async setDefaultAccount(id: string): Promise<void> {
    const response = await authFetch(`${API_BASE}/accounts/${id}/default`, {
      method: 'POST',
      headers,
    });

    if (!response.ok) {
      throw new Error(`Failed to set default account: ${response.statusText}`);
    }
  },

  // Get OAuth provider status (which providers are configured)
  async getOAuthStatus(): Promise<{ microsoft: boolean; google: boolean }> {
    const response = await authFetch(`${API_BASE}/oauth/status`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      throw new Error('Couldn’t check sign-in. Try again.');
    }

    return response.json();
  },

  async startGoogle(email: string, name: string, isDefault: boolean, signal: AbortSignal): Promise<{ authorization_url: string; state: string }> {
    const response = await authFetch(`${API_BASE}/oauth/google/authorize`, {
      method: 'POST', headers, signal, body: JSON.stringify({ email, name, is_default: isDefault }),
    });
    const result = await response.json();
    if (response.status === 429) throw new Error(busyMessage(retrySeconds(response)));
    if (!response.ok) throw new Error(result.error || 'Cannot start Google sign-in.');
    return result;
  },

  async finishGoogle(state: string, cancel = false, signal?: AbortSignal): Promise<true | number> {
    const response = await authFetch(`${API_BASE}/oauth/google/complete`, {
      method: 'POST', headers, signal, body: JSON.stringify({ state, cancel }),
    });
    // A normal 202 follows a 20-second wait on the Mac. Return the delay
    // before the next request, respecting a busy server's Retry-After.
    if (response.status === 202) return 0;
    if (response.status === 429) {
      const seconds = retrySeconds(response);
      if (seconds >= 600) throw new Error(busyMessage(seconds));
      return seconds;
    }
    if (!response.ok) {
      const result = await response.json().catch(() => ({}));
      throw new Error(result.error || 'Cannot finish Google sign-in. Try again.');
    }
    return true;
  },

  // Get Microsoft OAuth authorization URL
  // Naming the account lets the server store the tokens under it: an Outlook.com
  // token does not say whose it is.
  async getMicrosoftAuthUrl(email?: string): Promise<{ authorization_url: string; state: string }> {
    const query = email ? `?email=${encodeURIComponent(email)}` : '';
    const response = await authFetch(`${API_BASE}/oauth/microsoft/authorize${query}`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText }));
      throw new Error(error.error || 'Failed to get Microsoft authorization URL');
    }

    return response.json();
  },

  // Validate connection
  async validateConnection(id: string): Promise<{ success: boolean; message?: string }> {
    const response = await authFetch(`${API_BASE}/accounts/${id}/validate`, {
      method: 'POST',
      headers,
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({ message: response.statusText }));
      return {
        success: false,
        message: error.message || 'Connection validation failed',
      };
    }

    return { success: true };
  },
};
