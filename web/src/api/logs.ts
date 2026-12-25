import { api } from './client';
import type { LogListResponse } from './types';

export interface LogListParams {
  module?: string;
  keyword?: string;
  page?: number;
  pageSize?: number;
}

export const logsApi = {
  list: (params: LogListParams) => {
    const query = new URLSearchParams({
      page: String(params.page ?? 1),
      pageSize: String(params.pageSize ?? 20),
    });
    if (params.module) query.set('module', params.module);
    if (params.keyword) query.set('keyword', params.keyword);
    return api.get<LogListResponse>(`/logs?${query.toString()}`);
  },
  website: (site: string, kind: 'access' | 'error', lines = 200) =>
    api.get<string>(
      `/logs/website?site=${encodeURIComponent(site)}&kind=${kind}&lines=${lines}`,
    ),
  system: (lines = 300) => api.get<string>(`/logs/system?lines=${lines}`),
};
