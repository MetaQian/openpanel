/** 用户信息 */
export interface UserInfo {
  id: number;
  username: string;
  nickname: string;
  role: string;
}

/** 认证成功响应 */
export interface AuthResponse {
  token: string;
  tokenType: string;
  expiresIn: number;
  user: UserInfo;
}

/** 初始化状态 */
export interface SetupStatus {
  needSetup: boolean;
}

/** 系统概览 */
export interface Overview {
  host: HostInfo;
  cpu: CpuInfo;
  memory: MemoryInfo;
  disks: DiskInfo[];
  network: NetworkInfo;
  collectedAt: string;
}

export interface HostInfo {
  hostname: string;
  osName: string;
  osVersion: string;
  kernelVersion: string;
  bootTime: string;
  uptimeSeconds: number;
}

export interface CpuInfo {
  cores: number;
  model: string;
  usagePercent: number;
  loadAvg: [number, number, number];
}

export interface MemoryInfo {
  total: number;
  used: number;
  free: number;
  usagePercent: number;
  swapTotal: number;
  swapUsed: number;
}

export interface DiskInfo {
  name: string;
  mountPoint: string;
  fileSystem: string;
  total: number;
  used: number;
  usagePercent: number;
}

export interface NetworkInfo {
  totalReceived: number;
  totalTransmitted: number;
  interfaces: NetworkInterface[];
}

export interface NetworkInterface {
  name: string;
  received: number;
  transmitted: number;
}
