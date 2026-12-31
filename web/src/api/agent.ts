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
  fetchModels: (body: {
    accountId?: number;
    provider: string;
    baseUrl: string;
    apiKey: string;
  }) => api.post<string[]>('/model-accounts/fetch-models', body),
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
  action: (id: number, action: string) => api.post<string>(`/agents/${id}/action`, { action }),
  remove: (id: number) => api.del<void>(`/agents/${id}`),
  updateModel: (
    id: number,
    body: { modelAccountId?: number; model?: string; backupModel?: string },
  ) => api.put<void>(`/agents/${id}/model`, body),
};
