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

export const accountsApi = {
  // Auto-configure account settings from email address
  async autoConfig(emailAddress: string, password?: string): Promise<AutoConfigResult> {
    const response = await authFetch(`${API_BASE}/accounts/auto-config`, {
      method: 'POST',
      headers,
      body: JSON.stringify({
        email_address: emailAddress,
        password: password
      }),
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
    const response = await authFetch(`${API_BASE}/accounts/${id}`, {
      method: 'DELETE',
      headers,
    });

    if (!response.ok) {
      throw new Error(`Failed to delete account: ${response.statusText}`);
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
  async getOAuthStatus(): Promise<{ microsoft: boolean }> {
    const response = await authFetch(`${API_BASE}/oauth/status`, {
      method: 'GET',
      headers,
    });

    if (!response.ok) {
      return { microsoft: false };
    }

    return response.json();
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
