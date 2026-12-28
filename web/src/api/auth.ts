import { api } from './client';
import type { AuthResponse, SetupStatus, UserInfo } from './types';

export const authApi = {
  /** 查询是否需要初始化 */
  status: () => api.get<SetupStatus>('/auth/status'),
  /** 首次初始化 */
  setup: (body: { username: string; password: string; nickname?: string }) =>
    api.post<AuthResponse>('/auth/setup', body),
  /** 登录 */
  login: (body: { username: string; password: string }) =>
    api.post<AuthResponse>('/auth/login', body),
  /** 当前用户信息 */
  profile: () => api.get<UserInfo>('/auth/profile'),
  /** 登出 */
  logout: () => api.post<void>('/auth/logout'),
  /** 修改自己的密码 */
  changePassword: (body: { oldPassword: string; newPassword: string }) =>
    api.post<void>('/auth/password', body),
};
