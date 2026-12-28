import { api } from './client';
import type {
  ContainerDto,
  ContainerStat,
  DockerDaemonConfig,
  DockerStatus,
  ImageDto,
  NetworkDto,
  VolumeDto,
} from './types';

export const dockerApi = {
  status: () => api.get<DockerStatus>('/docker/status'),
  stats: () => api.get<ContainerStat[]>('/docker/stats'),
  config: () => api.get<DockerDaemonConfig>('/docker/config'),
  saveConfig: (cfg: DockerDaemonConfig) => api.post<void>('/docker/config', cfg),
  rawConfig: () => api.get<{ raw: string }>('/docker/config/raw'),
  saveRawConfig: (raw: string) => api.post<void>('/docker/config/raw', { raw }),
  restartDocker: () => api.post<void>('/docker/config/restart'),
  containers: (keyword?: string) => {
    const query = keyword ? `?keyword=${encodeURIComponent(keyword)}` : '';
    return api.get<ContainerDto[]>(`/docker/containers${query}`);
  },
  action: (id: string, action: string, force = false) =>
    api.post<void>(`/docker/containers/${id}/action`, { action, force }),
  logs: (id: string, tail = 200) =>
    api.get<{ logs: string }>(`/docker/containers/${id}/logs?tail=${tail}`),
  images: () => api.get<ImageDto[]>('/docker/images'),
  pull: (reference: string) => api.post<{ taskId: string }>('/docker/images/pull', { reference }),
  imageDelete: (id: string, force = false) =>
    api.post<void>(`/docker/images/${id}/delete`, { force }),
  networks: () => api.get<NetworkDto[]>('/docker/networks'),
  volumes: () => api.get<VolumeDto[]>('/docker/volumes'),
  volumeCreate: (name: string) => api.post<void>('/docker/volumes', { name }),
  volumeDelete: (name: string, force = false) =>
    api.post<void>(`/docker/volumes/${name}/delete`, { force }),
};
