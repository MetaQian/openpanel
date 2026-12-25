import { api } from './client';
import type { Overview } from './types';

export const dashboardApi = {
  overview: () => api.get<Overview>('/dashboard/overview'),
};
