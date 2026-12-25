import { api } from './client';
import type { GuideInfo, TaskState } from './types';

export const guideApi = {
  info: (module: string) => api.get<GuideInfo>(`/guide?module=${module}`),
  install: (module: string) => api.post<{ taskId: string }>('/guide/install', { module }),
  task: (id: string) => api.get<TaskState>(`/tasks/${id}`),
};
