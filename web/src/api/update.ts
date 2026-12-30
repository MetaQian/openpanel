import { api } from './client';
import type { UpdateCheck } from './types';

export const updateApi = {
  check: () => api.get<UpdateCheck>('/system/update/check'),
  run: (version?: string) => api.post<string>('/system/update/run', { version }),
};
