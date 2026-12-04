// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Dashboard API calls: background jobs.

import { API_BASE, apiRequest } from './request';

export const jobsApi = {
  // Jobs Management
  getJobs: async (params?: { status?: string; limit?: number; account_id?: string }): Promise<{
    jobs: Array<{
      job_id: string;
      instruction: string | null;
      status: string;
      result_data: string | null;
      error_message: string | null;
      started_at: string;
      updated_at: string;
      completed_at: string | null;
      resumable: boolean;
      retry_count: number;
      max_retries: number;
    }>;
    source: string;
  }> => {
    const searchParams = new URLSearchParams();
    if (params?.status) searchParams.append('status', params.status);
    if (params?.limit) searchParams.append('limit', params.limit.toString());
    if (params?.account_id) searchParams.append('account_id', params.account_id);
    const queryString = searchParams.toString();
    return await apiRequest<any>(`${API_BASE}/jobs${queryString ? `?${queryString}` : ''}`);
  },

  getJob: async (jobId: string): Promise<{
    job_id: string;
    instruction: string | null;
    status: string;
    result_data: string | null;
    error_message: string | null;
    started_at: string;
    updated_at: string;
    completed_at: string | null;
    resumable: boolean;
    retry_count: number;
    max_retries: number;
  }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/${jobId}`);
  },

  cancelJob: async (jobId: string): Promise<{ success: boolean; job_id: string; message: string }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/cancel`, {
      method: 'POST',
      body: JSON.stringify({ job_id: jobId }),
    });
  },

  deleteJob: async (jobId: string): Promise<{ success: boolean; deleted_job_id: string }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/${jobId}`, {
      method: 'DELETE',
    });
  },

  clearFinishedJobs: async (): Promise<{ success: boolean; deleted_count: number }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/finished`, {
      method: 'DELETE',
    });
  },

  pauseJob: async (jobId: string): Promise<{ success: boolean; job_id: string; message: string }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/pause`, {
      method: 'POST',
      body: JSON.stringify({ job_id: jobId }),
    });
  },

  resumeJob: async (jobId: string): Promise<{ success: boolean; job_id: string; message: string }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/resume`, {
      method: 'POST',
      body: JSON.stringify({ job_id: jobId }),
    });
  },

  startProcessEmailsJob: async (params: {
    instruction: string;
    account_id: string;
    folder?: string;
  }): Promise<{ job_id: string; status: string; message: string }> => {
    return await apiRequest<any>(`${API_BASE}/jobs/process-emails`, {
      method: 'POST',
      body: JSON.stringify(params),
    });
  },
};
