import { api } from './client';
import type {
  CacheCleanResult,
  CachePreview,
  DnsInfo,
  Fail2banInfo,
  HostEntry,
  SwapInfo,
  TimeInfo,
} from './types';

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

export const quickApi = {
  dnsInfo: () => api.get<DnsInfo>('/toolbox/dns'),
  dnsSet: (servers: string[]) => api.put<void>('/toolbox/dns', { servers }),
  swapInfo: () => api.get<SwapInfo>('/toolbox/swap'),
  swapCreate: (sizeGb: number) => api.post<void>('/toolbox/swap/create', { sizeGb }),
  swapDisable: () => api.post<void>('/toolbox/swap/disable'),
  swapEnable: () => api.post<void>('/toolbox/swap/enable'),
  swapRemove: () => api.post<void>('/toolbox/swap/remove'),
  timeInfo: () => api.get<TimeInfo>('/toolbox/time'),
  timeSetNtp: (enabled: boolean, servers: string[]) =>
    api.post<void>('/toolbox/time/ntp', { enabled, servers }),
  timeSet: (datetime: string) => api.post<void>('/toolbox/time/set', { datetime }),
};

export const fail2banApi = {
  info: () => api.get<Fail2banInfo>('/toolbox/fail2ban'),
  install: () => api.post<void>('/toolbox/fail2ban/install'),
  action: (action: string) => api.post<void>('/toolbox/fail2ban/action', { action }),
  config: (maxretry: number, bantime: number) =>
    api.post<void>('/toolbox/fail2ban/config', { maxretry, bantime }),
  unban: (ip: string) => api.post<void>('/toolbox/fail2ban/unban', { ip }),
};
