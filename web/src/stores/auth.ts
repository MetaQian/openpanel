import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import { authApi } from '../api/auth';
import type { UserInfo } from '../api/types';

interface AuthState {
  token: string | null;
  user: UserInfo | null;
  needSetup: boolean | null;
  setNeedSetup: (value: boolean | null) => void;
  login: (username: string, password: string) => Promise<void>;
  setup: (username: string, password: string, nickname?: string) => Promise<void>;
  logout: () => Promise<void>;
  loadProfile: () => Promise<void>;
  reset: () => void;
}

export const useAuthStore = create<AuthState>()(
  persist(
    (set) => ({
      token: null,
      user: null,
      needSetup: null,
      setNeedSetup: (needSetup) => set({ needSetup }),
      login: async (username, password) => {
        const res = await authApi.login({ username, password });
        set({ token: res.token, user: res.user });
      },
      setup: async (username, password, nickname) => {
        const res = await authApi.setup({ username, password, nickname });
        set({ token: res.token, user: res.user, needSetup: false });
      },
      logout: async () => {
        try {
          await authApi.logout();
        } catch {
          // 忽略登出接口错误，本地状态照常清除
        }
        set({ token: null, user: null });
      },
      loadProfile: async () => {
        const user = await authApi.profile();
        set({ user });
      },
      reset: () => set({ token: null, user: null }),
    }),
    {
      name: 'openpanel-auth',
      partialize: (state) => ({ token: state.token, user: state.user }),
    },
  ),
);
