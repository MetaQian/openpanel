import { api } from './client';
import type { CronExecution, CronJob } from './types';

export const cronApi = {
  list: () => api.get<CronJob[]>('/cron/jobs'),
  create: (body: { name: string; command: string; schedule: string }) =>
    api.post<CronJob>('/cron/jobs', body),
  update: (id: number, body: { command?: string; schedule?: string }) =>
    api.put<CronJob>(`/cron/jobs/${id}`, body),
  remove: (id: number) => api.del<void>(`/cron/jobs/${id}`),
  toggle: (id: number, enabled: boolean) =>
    api.post<void>(`/cron/jobs/${id}/toggle`, { enabled }),
  run: (id: number) => api.post<number>(`/cron/jobs/${id}/run`),
  executions: (id: number) => api.get<CronExecution[]>(`/cron/jobs/${id}/executions`),
  execution: (id: number) => api.get<CronExecution>(`/cron/executions/${id}`),
};
