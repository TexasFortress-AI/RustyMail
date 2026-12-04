// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The dashboard's server-sent event stream.

import { dashboardApi } from './dashboardApi';
import type { DashboardStats } from '@/types';
import { AuthenticatedEventStream } from '../eventStream';
import { API_BASE } from './request';

// Initialize EventSource for SSE
export const initEventSource = (
  onStatsUpdated: (data: DashboardStats) => void,
  onClientConnected: (data: any) => void,
  onClientDisconnected: (data: any) => void,
  onSystemAlert: (data: any) => void,
  onReconnected?: () => void
) => {
  // Connect to the real SSE endpoint. EventSource cannot send the API key,
  // so this uses AuthenticatedEventStream, which reconnects and sends
  // Last-Event-ID the same way.
  const eventSource = new AuthenticatedEventStream(`${API_BASE}/events`);

  let isReconnection = false;
  let connectionAttempts = 0;

  // Handle different event types
  eventSource.addEventListener('welcome', (event) => {
    try {
      const welcomeData = JSON.parse(event.data);
      if (welcomeData.reconnect) {
        console.log('SSE reconnected with client ID:', welcomeData.clientId);
        isReconnection = true;
        if (onReconnected) {
          onReconnected();
        }
      } else {
        console.log('SSE connected with client ID:', welcomeData.clientId);
      }
      connectionAttempts = 0; // Reset on successful connection
    } catch (e) {
      console.log('SSE connected:', event.data);
    }
  });

  eventSource.addEventListener('stats_update', (event) => {
    try {
      const data = JSON.parse(event.data);
      // Transform backend data to frontend format (same as getStats)
      const transformedData = {
        activeConnections: data.active_dashboard_sse_clients || 0,
        requestsPerMinute: data.requests_per_minute || 0,
        averageResponseTime: data.average_response_time_ms || 0,
        systemHealth: {
          status: data.system_health?.status || 'unknown',
          cpuUsage: Math.round(data.system_health?.cpu_usage || 0),
          memoryUsage: Math.round(data.system_health?.memory_usage || 0),
        },
        requestRate: [
          { timestamp: new Date(Date.now() - 120*60*1000), value: Math.max(0, data.requests_per_minute - 5) },
          { timestamp: new Date(Date.now() - 60*60*1000), value: Math.max(0, data.requests_per_minute - 2) },
          { timestamp: new Date(), value: data.requests_per_minute || 0 },
        ],
        lastUpdated: data.last_updated || new Date().toISOString(),
      };
      onStatsUpdated(transformedData);
    } catch (e) {
      console.error('Error parsing stats update:', e);
    }
  });

  eventSource.addEventListener('client_connected', (event) => {
    try {
      const data = JSON.parse(event.data);
      onClientConnected(data);
    } catch (e) {
      console.error('Error parsing client connected event:', e);
    }
  });

  eventSource.addEventListener('client_disconnected', (event) => {
    try {
      const data = JSON.parse(event.data);
      onClientDisconnected(data);
    } catch (e) {
      console.error('Error parsing client disconnected event:', e);
    }
  });

  eventSource.addEventListener('system_alert', (event) => {
    try {
      const data = JSON.parse(event.data);
      onSystemAlert(data);
    } catch (e) {
      console.error('Error parsing system alert event:', e);
    }
  });

  eventSource.addEventListener('error', (event) => {
    connectionAttempts++;
    if (eventSource.readyState === AuthenticatedEventStream.CONNECTING) {
      console.log(`SSE reconnecting... (attempt ${connectionAttempts})`);
    } else if (eventSource.readyState === AuthenticatedEventStream.CLOSED) {
      console.error('SSE connection closed permanently');
    } else {
      console.error('SSE error:', event);
    }
  });

  // AuthenticatedEventStream connection states (same as EventSource):
  // - CONNECTING (0): Connecting or reconnecting
  // - OPEN (1): Connected
  // - CLOSED (2): Connection closed and won't retry

  // Fallback: Fetch stats every 30 seconds as backup
  const fallbackStatsInterval = setInterval(async () => {
    try {
      const stats = await dashboardApi.getStats();
      onStatsUpdated(stats);
    } catch (error) {
      console.error('Error fetching stats fallback:', error);
    }
  }, 30000);

  // Return a cleanup function
  return () => {
    eventSource.close();
    clearInterval(fallbackStatsInterval);
  };
};
