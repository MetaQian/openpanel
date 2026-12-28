import { message } from 'antd';
import { useAuthStore } from '../stores/auth';
import { api } from './client';
import type { DbAccount, DbBackup, DbInfo, DbInstance } from './types';

export const dbApi = {
  instances: () => api.get<DbInstance[]>('/databases'),
  listDbs: (id: string) => api.get<DbInfo[]>(`/databases/${id}/dbs`),
  createDb: (id: string, name: string, opts?: { charset?: string; collation?: string }) =>
    api.post<void>(`/databases/${id}/dbs`, { name, ...opts }),
  dropDb: (id: string, name: string) =>
    api.del<void>(`/databases/${id}/dbs/${encodeURIComponent(name)}`),
  backup: (id: string) => api.post<DbBackup>(`/databases/${id}/backup`),
  restore: (id: string, backup: string) =>
    api.post<void>(`/databases/${id}/restore`, { backup }),
  backups: (id: string) => api.get<DbBackup[]>(`/databases/${id}/backups`),
  accounts: (id: string) => api.get<DbAccount[]>(`/databases/${id}/accounts`),
  createAccount: (id: string, body: { name: string; password: string; host?: string; grantDb?: string }) =>
    api.post<void>(`/databases/${id}/accounts`, body),
  dropAccount: (id: string, name: string, host?: string | null) =>
    api.del<void>(
      `/databases/${id}/accounts/${encodeURIComponent(name)}${host ? `?host=${encodeURIComponent(host)}` : ''}`,
    ),
  grants: (id: string, name: string, host?: string | null) =>
    api.get<string[]>(
      `/databases/${id}/accounts/${encodeURIComponent(name)}/grants${host ? `?host=${encodeURIComponent(host)}` : ''}`,
    ),
  updateAccount: (
    id: string,
    name: string,
    body: { password: string; host?: string; grantDbs?: string[] },
  ) => api.put<void>(`/databases/${id}/accounts/${encodeURIComponent(name)}`, body),

  /** 带认证头下载备份文件 */
  download: async (id: string, name: string) => {
    const token = useAuthStore.getState().token;
    const res = await fetch(
      `/api/v1/databases/${id}/backups/${encodeURIComponent(name)}/download`,
      { headers: token ? { Authorization: `Bearer ${token}` } : {} },
    );
    if (!res.ok) {
      message.error(`下载失败 (HTTP ${res.status})`);
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    a.click();
    URL.revokeObjectURL(url);
  },
};
