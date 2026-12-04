// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Dashboard API calls: stats, connected clients, server config.

import type { DashboardStats, ClientListResponse, ServerConfig } from '@/types';
import { API_BASE, apiRequest } from './request';

export const dashboardApi = {
  // Get dashboard statistics
  getStats: async (): Promise<DashboardStats> => {
    const data = await apiRequest<any>(`${API_BASE}/stats`);

    // Transform backend data to frontend format
    return {
      activeConnections: data.active_dashboard_sse_clients || 0,
      requestsPerMinute: data.requests_per_minute || 0,
      averageResponseTime: data.average_response_time_ms || 0,
      systemHealth: {
        status: data.system_health?.status || 'unknown',
        cpuUsage: Math.round(data.system_health?.cpu_usage || 0),
        memoryUsage: Math.round(data.system_health?.memory_usage || 0),
      },
      requestRate: [
        // Generate mock chart data for now since backend doesn't provide historical data yet
        { timestamp: new Date(Date.now() - 120*60*1000), value: Math.max(0, data.requests_per_minute - 5) },
        { timestamp: new Date(Date.now() - 60*60*1000), value: Math.max(0, data.requests_per_minute - 2) },
        { timestamp: new Date(), value: data.requests_per_minute || 0 },
      ],
      lastUpdated: data.last_updated || new Date().toISOString(),
    };
  },

  // Get client list with pagination and optional filtering
  getClients: async (page: number = 1, limit: number = 10, filter?: string): Promise<ClientListResponse> => {
    const params = new URLSearchParams({
      page: page.toString(),
      limit: limit.toString(),
    });

    if (filter) {
      params.append('filter', filter);
    }

    const data = await apiRequest<any>(`${API_BASE}/clients?${params}`);

    // Transform backend data to frontend format
    return {
      clients: data.clients.map((client: any) => ({
        id: client.id,
        type: client.type,
        ipAddress: client.ip_address,
        userAgent: client.user_agent || 'Unknown',
        connectedAt: client.connected_at,
        lastActivity: client.last_activity,
        status: client.status,
      })),
      pagination: {
        total: data.pagination.total,
        page: data.pagination.page,
        limit: data.pagination.limit,
        totalPages: data.pagination.total_pages,
      },
    };
  },

  // Get server configuration
  getConfig: async (): Promise<ServerConfig> => {
    const data = await apiRequest<any>(`${API_BASE}/config`);

    // Transform backend data to frontend format
    return {
      activeAdapter: {
        id: 'current',
        name: `IMAP (${data.imap.host}:${data.imap.port})`,
        type: 'imap',
        host: data.imap.host,
        port: data.imap.port,
        username: data.imap.user,
        isActive: true,
      },
      availableAdapters: [
        {
          id: 'current',
          name: `IMAP (${data.imap.host}:${data.imap.port})`,
          type: 'imap',
          host: data.imap.host,
          port: data.imap.port,
          username: data.imap.user,
          isActive: true,
        }
      ],
      settings: {
        dashboard: {
          enabled: data.dashboard?.enabled || false,
          port: data.dashboard?.port || parseInt(import.meta.env.VITE_DASHBOARD_PORT || '0'),
        },
        rest: {
          enabled: data.rest?.enabled || false,
          host: data.rest?.host || import.meta.env.VITE_REST_HOST || '',
          port: data.rest?.port || parseInt(import.meta.env.VITE_REST_PORT || '0'),
        }
      }
    };
  },

  // Set active IMAP adapter - for now just return current config since backend doesn't support multiple adapters yet
  setActiveAdapter: async (adapterId: string): Promise<ServerConfig> => {
    // For now, just return the current config since backend doesn't support switching adapters yet
    return dashboardApi.getConfig();
  },
};
