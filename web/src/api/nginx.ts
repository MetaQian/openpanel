import { api } from './client';
import type { NginxStatus, Website } from './types';

export const nginxApi = {
  status: () => api.get<NginxStatus>('/nginx/status'),
  sites: () => api.get<Website[]>('/nginx/sites'),
  createSite: (body: {
    name: string;
    domain: string;
    kind: string;
    root?: string;
    proxyPass?: string;
  }) => api.post<Website>('/nginx/sites', body),
  deleteSite: (id: number) => api.del<void>(`/nginx/sites/${id}`),
};
