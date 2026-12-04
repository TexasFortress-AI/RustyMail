// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The SMTP tab: server, port, TLS and login.

import React from 'react';
import { Input } from '../../../components/ui/input';
import { Label } from '../../../components/ui/label';
import { Switch } from '../../../components/ui/switch';
import { TabsContent } from '../../../components/ui/tabs';
import { SuggestedInput } from '../SuggestedInput';
import { suggestedSmtpHost } from '../accountFormFill';
import type { Account, AccountFormData } from '../../../types';

interface SmtpTabProps {
  account: Account | null | undefined;
  formData: AccountFormData;
  setFormData: React.Dispatch<React.SetStateAction<AccountFormData>>;
}

export const SmtpTab: React.FC<SmtpTabProps> = ({
  account,
  formData,
  setFormData,
}) => {
  return (
    <TabsContent value="smtp" className="space-y-4">
      <div className="grid grid-cols-2 gap-4">
        <div className="space-y-2">
          <Label htmlFor="smtp_host">SMTP Server</Label>
          <SuggestedInput
            id="smtp_host"
            value={formData.smtp_host || ''}
            onChange={(value) => setFormData({ ...formData, smtp_host: value })}
            suggestion={suggestedSmtpHost(formData.imap_host)}
            placeholder="e.g. smtp.example.com"
          />
        </div>

        <div className="space-y-2">
          <Label htmlFor="smtp_port">Port</Label>
          <Input
            id="smtp_port"
            type="number"
            value={formData.smtp_port}
            onChange={(e) =>
              setFormData({
                ...formData,
                smtp_port: parseInt(e.target.value) || undefined,
              })
            }
          />
        </div>
      </div>

      <div className="space-y-2">
        <Label htmlFor="smtp_user">Username</Label>
        <Input
          id="smtp_user"
          value={formData.smtp_user}
          onChange={(e) =>
            setFormData({ ...formData, smtp_user: e.target.value })
          }
          placeholder="Usually your email address"
        />
      </div>

      <div className="space-y-2">
        <Label htmlFor="smtp_pass">Password</Label>
        <Input
          id="smtp_pass"
          type="password"
          value={formData.smtp_pass}
          onChange={(e) =>
            setFormData({ ...formData, smtp_pass: e.target.value })
          }
          placeholder={account ? 'Leave blank to keep current' : ''}
        />
      </div>

      <div className="space-y-2">
        <div className="flex items-center space-x-2">
          <Switch
            id="smtp_use_tls"
            checked={formData.smtp_use_tls}
            onCheckedChange={(checked) =>
              setFormData({ ...formData, smtp_use_tls: checked })
            }
          />
          <Label htmlFor="smtp_use_tls">Use TLS/SSL</Label>
        </div>

        <div className="flex items-center space-x-2">
          <Switch
            id="smtp_use_starttls"
            checked={formData.smtp_use_starttls}
            onCheckedChange={(checked) =>
              setFormData({ ...formData, smtp_use_starttls: checked })
            }
          />
          <Label htmlFor="smtp_use_starttls">Use STARTTLS</Label>
        </div>
      </div>
    </TabsContent>
  );
};
