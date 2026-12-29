import { message } from 'antd';
import { useAuthStore } from '../stores/auth';

const BASE = '/api/v1';

export class ApiError extends Error {
  status: number;
  code: number;

  constructor(status: number, code: number, msg: string) {
    super(msg);
    this.status = status;
    this.code = code;
  }
}

interface RequestOptions {
  method?: string;
  body?: unknown;
}

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const token = useAuthStore.getState().token;
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  let res: Response;
  try {
    res = await fetch(`${BASE}${path}`, {
      method: options.method ?? 'GET',
      headers,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
    });
  } catch {
    message.error('网络连接失败，请检查后端服务是否运行');
    throw new ApiError(0, 0, '网络连接失败');
  }

  if (res.status === 204) {
    return undefined as T;
  }

  let data: { code?: number; message?: string } | null = null;
  try {
    data = await res.json();
  } catch {
    // 空响应体
  }

  if (!res.ok) {
    const msg = data?.message || `请求失败 (HTTP ${res.status})`;
    // 先提示错误原因（登录失败等 401 也要能看到具体信息）
    message.error(msg);
    if (res.status === 401) {
      useAuthStore.getState().reset();
      if (!window.location.pathname.startsWith('/login')) {
        window.location.href = '/login';
      }
    }
    throw new ApiError(res.status, data?.code ?? res.status, msg);
  }

  return data as T;
}

export const api = {
  get: <T>(path: string) => request<T>(path),
  post: <T>(path: string, body?: unknown) => request<T>(path, { method: 'POST', body }),
  put: <T>(path: string, body?: unknown) => request<T>(path, { method: 'PUT', body }),
  del: <T>(path: string) => request<T>(path, { method: 'DELETE' }),
};
