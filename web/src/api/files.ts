import { api } from './client';
import { useAuthStore } from '../stores/auth';
import type { FileListResponse, ReadResponse, TrashEntry } from './types';

export interface ListParams {
  path: string;
  keyword?: string;
  page?: number;
  pageSize?: number;
}

/** 上传：multipart/form-data，需携带认证头，单独走 fetch */
async function uploadFiles(dir: string, files: File[], overwrite: boolean): Promise<void> {
  const form = new FormData();
  for (const file of files) {
    form.append('files', file);
  }
  const token = useAuthStore.getState().token;
  const params = new URLSearchParams({ dir, overwrite: String(overwrite) });
  const res = await fetch(`/api/v1/files/upload?${params.toString()}`, {
    method: 'POST',
    headers: token ? { Authorization: `Bearer ${token}` } : {},
    body: form,
  });
  if (!res.ok) {
    let message = `上传失败 (HTTP ${res.status})`;
    try {
      const body = await res.json();
      if (body?.message) message = body.message;
    } catch {
      // 忽略
    }
    throw new Error(message);
  }
}

/** 下载：拉取为 blob 后触发浏览器保存 */
async function downloadFile(path: string, filename?: string): Promise<void> {
  const token = useAuthStore.getState().token;
  const res = await fetch(`/api/v1/files/download?path=${encodeURIComponent(path)}`, {
    headers: token ? { Authorization: `Bearer ${token}` } : {},
  });
  if (!res.ok) {
    throw new Error(`下载失败 (HTTP ${res.status})`);
  }
  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename || path.split('/').filter(Boolean).pop() || 'download';
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(url);
}

export const filesApi = {
  list: (params: ListParams) => {
    const query = new URLSearchParams({
      path: params.path,
      page: String(params.page ?? 1),
      pageSize: String(params.pageSize ?? 50),
    });
    if (params.keyword) query.set('keyword', params.keyword);
    return api.get<FileListResponse>(`/files/list?${query.toString()}`);
  },
  read: (path: string) => api.get<ReadResponse>(`/files/read?path=${encodeURIComponent(path)}`),
  write: (path: string, content: string) => api.post<void>('/files/write', { path, content }),
  mkdir: (path: string) => api.post<void>('/files/mkdir', { path }),
  rename: (from: string, to: string) => api.post<void>('/files/rename', { from, to }),
  remove: (paths: string[]) => api.post<void>('/files/delete', { paths }),
  chmod: (path: string, mode: string) => api.post<void>('/files/chmod', { path, mode }),
  upload: uploadFiles,
  download: downloadFile,
  compress: (paths: string[], dest?: string) =>
    api.post<{ archive: string }>('/files/archive/compress', { paths, dest }),
  extract: (archive: string, dest?: string) =>
    api.post<void>('/files/archive/extract', { archive, dest }),
  trashList: () => api.get<TrashEntry[]>('/files/trash'),
  trashMove: (paths: string[]) => api.post<void>('/files/trash', { paths }),
  trashRestore: (id: string) => api.post<void>('/files/trash/restore', { id }),
  trashDelete: (id: string) => api.post<void>('/files/trash/delete', { id }),
  trashEmpty: () => api.post<void>('/files/trash/empty'),
};
