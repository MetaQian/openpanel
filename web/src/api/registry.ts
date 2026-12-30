import { api } from './client';
import type { RegistryCredential } from './types';

export const registryApi = {
  list: () => api.get<RegistryCredential[]>('/registries'),
  upsert: (body: { registry: string; username: string; password: string }) =>
    api.post<void>('/registries', body),
  remove: (id: number) => api.del<void>(`/registries/${id}`),
};
