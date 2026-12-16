// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.


export * from './mcp';

// Stats Types
export interface DashboardStats {
  activeConnections: number;
  requestRate: RequestRateData[];
  systemHealth: SystemHealth;
  lastUpdated: string; // ISO timestamp
}

export interface RequestRateData {
  timestamp: string;
  value: number;
}

export interface SystemHealth {
  status: 'healthy' | 'degraded' | 'critical';
  memoryUsage: number; // percentage
  cpuUsage: number; // percentage
}

// Client Types
export interface ClientInfo {
  id: string;
  type: 'SSE' | 'API' | 'Console';
  connectedAt: string; // ISO timestamp
  status: 'Active' | 'Idle' | 'Disconnecting';
  lastActivity: string; // ISO timestamp
  ipAddress?: string;
  userAgent?: string;
}

export interface ClientListResponse {
  clients: ClientInfo[];
  pagination: {
    total: number;
    page: number;
    limit: number;
    totalPages: number;
  }
}

// Config Types
export interface ServerConfig {
  activeAdapter: ImapAdapter;
  availableAdapters: ImapAdapter[];
  version: string;
  uptime: number; // seconds
}

export interface ImapAdapter {
  id: string;
  name: string;
  description: string;
  isActive: boolean;
}

// Chatbot Types
export interface ChatbotQuery {
  query: string;
  conversation_id?: string;
  current_folder?: string;
    account_id?: string;
  enabled_tools?: string[];
}

export interface ChatbotResponse {
  text: string;
  conversation_id: string;
  emailData?: EmailData;
  followupSuggestions?: string[];
  pendingActions?: PendingAction[];
}

/** A call the assistant's model made that only the owner can run (send,
 * delete, move...). It was not run; the owner confirms it with a click. */
export interface PendingAction {
  id: string;
  tool: string;
  variant: string;
  parameters: Record<string, unknown>;
  /** The messages it acts on, described by the server: "uid N: sender, subject". */
  affected: string[];
}

export interface ChatMessage {
  id: string;
  type: 'user' | 'ai';
  text: string;
  timestamp: string;
  emailData?: EmailData;
  followupSuggestions?: string[];
  pendingActions?: PendingAction[];
}

export interface EmailData {
  // Various email-related data returned by chatbot
  messages?: EmailMessage[];
  count?: number;
  folders?: EmailFolder[];
}

export interface EmailMessage {
  id: string;
  subject: string;
  from: string;
  date: string;
  snippet: string;
  isRead: boolean;
}

export interface EmailFolder {
  name: string;
  count: number;
  unreadCount: number;
}

// Attachment Types
export interface AttachmentInfo {
  filename: string;
  size_bytes: number;
  content_type?: string;
  downloaded_at: string; // ISO timestamp
  storage_path: string;
}

export interface ListAttachmentsResponse {
  success: boolean;
  message_id: string;
  account_id: string;
  attachments: AttachmentInfo[];
  count: number;
}

// SSE Event Types
export interface SSEEvent {
  type: 'stats_updated' | 'client_connected' | 'client_disconnected' | 'system_alert';
  timestamp: Date;
  data: any;
}

// Connection Status Types
export type ConnectionStatus = 'success' | 'failed' | 'unknown';

export interface ConnectionAttempt {
  timestamp: string; // ISO timestamp
  status: ConnectionStatus;
  message: string;
}

export interface AccountConnectionStatus {
  email_address: string;
  imap: ConnectionAttempt;
  smtp: ConnectionAttempt;
}

// Account Types
export interface Account {
  id: string;
  account_name: string;
  email_address: string;
  provider_type?: string;
  imap_host: string;
  imap_port: number;
  imap_user: string;
  imap_use_tls: boolean;
  imap_use_starttls: boolean;
  smtp_host?: string;
  smtp_port?: number;
  smtp_user?: string;
  smtp_use_tls?: boolean;
  smtp_use_starttls?: boolean;
  oauth_provider?: string;
  oauth_token_expiry?: number | null;
  is_active: boolean;
  is_default: boolean;
  connection_status?: AccountConnectionStatus;
}

export interface AutoConfigResult {
  provider_found: boolean;
  provider_type?: string;
  display_name?: string;
  imap_host?: string;
  imap_port?: number;
  imap_use_tls?: boolean;
  imap_use_starttls?: boolean;
  smtp_host?: string;
  smtp_port?: number;
  smtp_use_tls?: boolean;
  smtp_use_starttls?: boolean;
  supports_oauth: boolean;
  oauth_provider?: string;
}

export interface AccountFormData {
  account_name: string;
  email_address: string;
  provider_type?: string;
  imap_host: string;
  imap_port: number;
  imap_user: string;
  imap_pass: string;
  imap_use_tls: boolean;
  imap_use_starttls: boolean;
  smtp_host?: string;
  smtp_port?: number;
  smtp_user?: string;
  smtp_pass?: string;
  smtp_use_tls?: boolean;
  smtp_use_starttls?: boolean;
  is_default: boolean;
  validate_connection?: boolean;
  // "microsoft" for an account that signs in with Microsoft instead of a password.
  oauth_provider?: string;
}
