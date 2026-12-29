import { api } from './client';
import type { AppInstall, AppInstallBody, AppMeta, PortCheckResult } from './types';

export const appstoreApi = {
  sync: () => api.post<number>('/apps/sync'),
  catalog: () => api.get<AppMeta[]>('/apps/catalog'),
  categories: () => api.get<string[]>('/apps/categories'),
  template: (key: string) => api.get<string>(`/apps/template?key=${encodeURIComponent(key)}`),
  portCheck: (port: number, external: boolean) =>
    api.get<PortCheckResult>(
      `/apps/port-check?port=${port}&addr=${external ? '0.0.0.0' : '127.0.0.1'}`,
    ),
  getRegistry: () => api.get<{ url: string }>('/settings/apps-registry'),
  setRegistry: (url: string) =>
    api.post<{ url: string; synced: boolean; error?: string | null }>(
      '/settings/apps-registry',
      { url },
    ),
  installed: () => api.get<AppInstall[]>('/apps/installed'),
  install: (body: AppInstallBody) => api.post<string>('/apps/install', body),
  uninstall: (id: number) => api.post<void>('/apps/uninstall', { id }),
};
