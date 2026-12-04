// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The IMAP tab: server, port, TLS and login.

import React from 'react';
import { Input } from '../../../components/ui/input';
import { Label } from '../../../components/ui/label';
import { Switch } from '../../../components/ui/switch';
import { TabsContent } from '../../../components/ui/tabs';
import type { Account, AccountFormData } from '../../../types';

interface ImapTabProps {
  account: Account | null | undefined;
  formData: AccountFormData;
  setFormData: React.Dispatch<React.SetStateAction<AccountFormData>>;
}

export const ImapTab: React.FC<ImapTabProps> = ({
  account,
  formData,
  setFormData,
}) => {
  return (
    <TabsContent value="imap" className="space-y-4">
      <div className="grid grid-cols-2 gap-4">
        <div className="space-y-2">
          <Label htmlFor="imap_host">IMAP Server *</Label>
          <Input
            id="imap_host"
            value={formData.imap_host}
            onChange={(e) =>
              setFormData({ ...formData, imap_host: e.target.value })
            }
            placeholder="e.g. imap.example.com"
            required
          />
        </div>

        <div className="space-y-2">
          <Label htmlFor="imap_port">Port *</Label>
          <Input
            id="imap_port"
            type="number"
            value={formData.imap_port}
            onChange={(e) =>
              setFormData({ ...formData, imap_port: parseInt(e.target.value) || 993 })
            }
            required
          />
        </div>
      </div>

      <div className="space-y-2">
        <Label htmlFor="imap_user">Username *</Label>
        <Input
          id="imap_user"
          value={formData.imap_user}
          onChange={(e) =>
            setFormData({ ...formData, imap_user: e.target.value })
          }
          placeholder="Usually your email address"
          required
        />
      </div>

      <div className="space-y-2">
        <Label htmlFor="imap_pass">Password *</Label>
        <Input
          id="imap_pass"
          type="password"
          value={formData.imap_pass}
          onChange={(e) =>
            setFormData({ ...formData, imap_pass: e.target.value })
          }
          placeholder={account ? 'Leave blank to keep current' : ''}
          required={!account}
        />
      </div>

      <div className="flex items-center space-x-2">
        <Switch
          id="imap_use_tls"
          checked={formData.imap_use_tls}
          onCheckedChange={(checked) =>
            setFormData({
              ...formData,
              imap_use_tls: checked,
              imap_use_starttls: checked ? false : formData.imap_use_starttls,
              imap_port: checked && formData.imap_port === 143 ? 993 : formData.imap_port,
            })
          }
        />
        <Label htmlFor="imap_use_tls">Use TLS/SSL</Label>
      </div>

      <div className="flex items-center space-x-2">
        <Switch
          id="imap_use_starttls"
          checked={formData.imap_use_starttls}
          onCheckedChange={(checked) =>
            setFormData({
              ...formData,
              imap_use_starttls: checked,
              imap_use_tls: checked ? false : formData.imap_use_tls,
              imap_port: checked && formData.imap_port === 993 ? 143 : formData.imap_port,
            })
          }
        />
        <Label htmlFor="imap_use_starttls">Use STARTTLS</Label>
      </div>
    </TabsContent>
  );
};
