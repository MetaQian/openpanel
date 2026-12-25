import { api } from './client';
import type { PortsResponse, ProcessListResponse } from './types';

export interface ProcessListParams {
  keyword?: string;
  sortBy?: string;
  order?: string;
  page?: number;
  pageSize?: number;
}

export const processesApi = {
  list: (params: ProcessListParams) => {
    const query = new URLSearchParams({
      page: String(params.page ?? 1),
      pageSize: String(params.pageSize ?? 50),
    });
    if (params.keyword) query.set('keyword', params.keyword);
    if (params.sortBy) query.set('sortBy', params.sortBy);
    if (params.order) query.set('order', params.order);
    return api.get<ProcessListResponse>(`/process/list?${query.toString()}`);
  },
  kill: (pid: number, force: boolean) => api.post<void>('/process/kill', { pid, force }),
  ports: () => api.get<PortsResponse>('/process/ports'),
};
