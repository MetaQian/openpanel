import { api } from './client';
import type { RuntimeEnv, RuntimeModule } from './types';

export interface RuntimeSaveBody {
  name: string;
  type: string;
  version: string;
  sourceDir: string;
  runCmd: string;
  port: number;
  env: { key: string; value: string }[];
  mountDirs: string[];
  restartPolicy: string;
}

export const runtimeApi = {
  list: () => api.get<RuntimeEnv[]>('/runtimes'),
  create: (body: RuntimeSaveBody) => api.post<RuntimeEnv>('/runtimes', body),
  update: (id: number, body: RuntimeSaveBody) => api.put<RuntimeEnv>(`/runtimes/${id}`, body),
  remove: (id: number) => api.del<void>(`/runtimes/${id}`),
  action: (id: number, action: string) => api.post<void>(`/runtimes/${id}/action`, { action }),
  logs: (id: number, tail = 200) => api.get<string>(`/runtimes/${id}/logs?tail=${tail}`),
  modules: (id: number) => api.get<RuntimeModule[]>(`/runtimes/${id}/modules`),
  installModule: (id: number, pkg: string) =>
    api.post<string>(`/runtimes/${id}/modules`, { pkg }),
  uninstallModule: (id: number, pkg: string) =>
    api.post<string>(`/runtimes/${id}/modules/uninstall`, { pkg }),
};
