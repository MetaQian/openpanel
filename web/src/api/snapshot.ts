import { api } from './client';
import type { Snapshot } from './types';

export const snapshotApi = {
  list: () => api.get<Snapshot[]>('/snapshots'),
  create: (note: string) => api.post<string>('/snapshots', { note }),
  remove: (id: number) => api.del<void>(`/snapshots/${id}`),
  restore: (id: number) => api.post<void>(`/snapshots/${id}/restore`),
};
