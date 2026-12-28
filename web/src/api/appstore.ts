import { api } from './client';
import type { AppInstall, AppInstallBody, AppMeta } from './types';

export const appstoreApi = {
  sync: () => api.post<number>('/apps/sync'),
  catalog: () => api.get<AppMeta[]>('/apps/catalog'),
  template: (key: string) => api.get<string>(`/apps/template?key=${encodeURIComponent(key)}`),
  installed: () => api.get<AppInstall[]>('/apps/installed'),
  install: (body: AppInstallBody) => api.post<string>('/apps/install', body),
  uninstall: (id: number) => api.post<void>('/apps/uninstall', { id }),
};
