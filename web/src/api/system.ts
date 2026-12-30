import { api } from './client';
import type { DiskEntry, NetworkInfoDto, SystemInfo } from './types';

export const systemApi = {
  info: () => api.get<SystemInfo>('/system/info'),
  setHostname: (name: string) => api.post<void>('/system/hostname', { name }),
  setTimezone: (timezone: string) => api.post<void>('/system/timezone', { timezone }),
  network: () => api.get<NetworkInfoDto>('/system/network'),
  disks: () => api.get<DiskEntry[]>('/system/disks'),
};

export const systemExtraApi = {
  restart: () => api.post<void>('/system/restart'),
};
