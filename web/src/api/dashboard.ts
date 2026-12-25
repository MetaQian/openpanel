import { api } from './client';
import type { HistoryResponse, Overview } from './types';

export const dashboardApi = {
  overview: () => api.get<Overview>('/dashboard/overview'),
  history: (range: string) => api.get<HistoryResponse>(`/dashboard/history?range=${range}`),
};
