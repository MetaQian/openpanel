import { api } from './client';
import type { UserProfile } from './types';

export const userApi = {
  list: () => api.get<UserProfile[]>('/users'),
  create: (body: {
    username: string;
    password: string;
    nickname?: string;
    role?: string;
  }) => api.post<void>('/users', body),
  update: (id: number, body: { nickname?: string; role?: string }) =>
    api.put<void>(`/users/${id}`, body),
  resetPassword: (id: number, password: string) =>
    api.post<void>(`/users/${id}/password`, { password }),
  remove: (id: number) => api.del<void>(`/users/${id}`),
};
