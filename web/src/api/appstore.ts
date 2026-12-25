import { api } from './client';
import type { AppInstall, AppMeta } from './types';

export const appstoreApi = {
  catalog: () => api.get<AppMeta[]>('/apps/catalog'),
  installed: () => api.get<AppInstall[]>('/apps/installed'),
  install: (body: { key: string; name: string; params: Record<string, string> }) =>
    api.post<string>('/apps/install', body),
  uninstall: (id: number) => api.post<void>('/apps/uninstall', { id }),
};
