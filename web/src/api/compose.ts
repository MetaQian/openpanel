import { api } from './client';
import type { ComposeProject } from './types';

export const composeApi = {
  list: () => api.get<ComposeProject[]>('/compose/projects'),
  save: (name: string, content: string) =>
    api.post<void>('/compose/projects', { name, content }),
  readFile: (name: string) => api.get<string>(`/compose/projects/${name}/file`),
  updateFile: (name: string, content: string) =>
    api.post<void>(`/compose/projects/${name}/file`, { name, content }),
  validate: (name: string, content: string) =>
    api.post<void>(`/compose/projects/${name}/validate`, { name, content }),
  readEnv: (name: string) => api.get<string>(`/compose/projects/${name}/env`),
  writeEnv: (name: string, content: string) =>
    api.post<void>(`/compose/projects/${name}/env`, { name, content }),
  action: (name: string, action: string) =>
    api.post<{ taskId: string }>(`/compose/projects/${name}/action`, { action }),
  logs: (name: string, tail = 100) =>
    api.get<string>(`/compose/projects/${name}/logs?tail=${tail}`),
  remove: (name: string) => api.del<void>(`/compose/projects/${name}`),
};
