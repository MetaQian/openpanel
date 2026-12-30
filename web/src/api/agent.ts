import { api } from './client';
import type { Agent, ModelAccount } from './types';

export const agentApi = {
  modelAccounts: () => api.get<ModelAccount[]>('/model-accounts'),
  modelAccountUpsert: (body: {
    name: string;
    provider: string;
    baseUrl: string;
    apiKey: string;
    models: string[];
  }) => api.post<void>('/model-accounts', body),
  modelAccountRemove: (id: number) => api.del<void>(`/model-accounts/${id}`),
  list: () => api.get<Agent[]>('/agents'),
  create: (body: {
    name: string;
    template: string;
    version: string;
    webuiPort: number;
    allowAddresses: string[];
    modelAccountId?: number;
    model?: string;
    backupModel?: string;
  }) => api.post<string>('/agents', body),
  action: (id: number, action: string) => api.post<void>(`/agents/${id}/action`, { action }),
};
