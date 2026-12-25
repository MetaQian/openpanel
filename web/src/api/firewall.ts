import { api } from './client';
import type { FirewallStatus } from './types';

export const firewallApi = {
  status: () => api.get<FirewallStatus>('/firewall/status'),
  addRule: (body: { port: number; proto: string; comment?: string }) =>
    api.post<void>('/firewall/rules', body),
  deleteRule: (body: { index?: number; port?: number; proto?: string }) =>
    api.post<void>('/firewall/rules/delete', body),
  setActive: (active: boolean) => api.post<void>('/firewall/active', { active }),
};
