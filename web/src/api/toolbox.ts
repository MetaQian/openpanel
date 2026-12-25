import { api } from './client';
import type { CacheCleanResult, CachePreview, HostEntry } from './types';

export const toolboxApi = {
  cachePreview: () => api.get<CachePreview>('/toolbox/cache'),
  cacheClean: (targets: string[]) =>
    api.post<CacheCleanResult>('/toolbox/cache/clean', { targets }),
  hostsList: () => api.get<HostEntry[]>('/toolbox/hosts'),
  hostsAdd: (ip: string, hostnames: string) =>
    api.post<void>('/toolbox/hosts', { ip, hostnames }),
  hostsDelete: (index: number) =>
    api.post<void>('/toolbox/hosts/delete', { index }),
};
