import { api } from './client';
import type { UpdateState } from './types';

export const updateApi = {
  /** 读取本地持久化的更新状态（不联网） */
  state: () => api.get<UpdateState>('/system/update/state'),
  /** 联网重检一次并落库 */
  check: () => api.post<UpdateState>('/system/update/check'),
  run: (version?: string) => api.post<string>('/system/update/run', { version }),
};
