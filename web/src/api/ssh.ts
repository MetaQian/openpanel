import { api } from './client';
import type { SshLogin, SshSession, SshStatus } from './types';

export const sshApi = {
  status: () => api.get<SshStatus>('/ssh/status'),
  sessions: () => api.get<SshSession[]>('/ssh/sessions'),
  logins: () => api.get<SshLogin[]>('/ssh/logins'),
  restart: () => api.post<void>('/ssh/restart'),
};
