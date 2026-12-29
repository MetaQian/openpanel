import { api } from './client';
import type { NginxCert, NginxStatus, Website } from './types';

export const nginxApi = {
  status: () => api.get<NginxStatus>('/nginx/status'),
  sites: () => api.get<Website[]>('/nginx/sites'),
  createSite: (body: {
    name: string;
    domain: string;
    kind: string;
    root?: string;
    proxyPass?: string;
    remarks?: string;
    listenIpv6?: boolean;
    sslCertId?: number;
  }) => api.post<Website>('/nginx/sites', body),
  updateSite: (
    id: number,
    body: {
      domain?: string;
      root?: string;
      proxyPass?: string;
      remarks?: string;
      forceHttps?: boolean;
      sslCertId?: number | null;
      rewrite?: string;
      denyIps?: string;
      listenIpv6?: boolean;
    },
  ) => api.put<Website>(`/nginx/sites/${id}`, body),
  setDefault: (id: number) => api.post<void>(`/nginx/sites/${id}/default`),
  deleteSite: (id: number) => api.del<void>(`/nginx/sites/${id}`),
  logs: (id: number) => api.get<string>(`/nginx/sites/${id}/logs`),
  getConf: (id: number) => api.get<string>(`/nginx/sites/${id}/conf`),
  putConf: (id: number, content: string) =>
    api.put<void>(`/nginx/sites/${id}/conf`, { content }),
  certs: () => api.get<NginxCert[]>('/nginx/certs'),
  createCert: (body: { name: string; cert: string; key: string }) =>
    api.post<NginxCert>('/nginx/certs', body),
  deleteCert: (id: number) => api.del<void>(`/nginx/certs/${id}`),
  acmeApply: (body: { domains: string[]; email?: string; challenge: string; name?: string }) =>
    api.post<string>('/nginx/certs/acme/apply', body),
  renewCert: (id: number) => api.post<string>(`/nginx/certs/${id}/renew`),
};
