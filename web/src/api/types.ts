/** 用户信息 */
export interface UserInfo {
  id: number;
  username: string;
  nickname: string;
  role: string;
}

/** 用户档案（用户管理） */
export interface UserProfile {
  id: number;
  username: string;
  nickname: string;
  role: string;
  status: string;
  createdAt: string;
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

/** 监控历史采样点 */
export interface HistoryPoint {
  ts: number;
  cpu: number;
  memUsed: number;
  memTotal: number;
  swapUsed: number;
  load1: number;
  load5: number;
  load15: number;
  netRxRate: number;
  netTxRate: number;
}

export interface HistoryDiskPoint {
  ts: number;
  usedPercent: number;
}

export interface HistoryDisk {
  mount: string;
  total: number;
  points: HistoryDiskPoint[];
}

export interface HistoryResponse {
  range: string;
  points: HistoryPoint[];
  disks: HistoryDisk[];
}

/** 文件条目 */
export interface FileEntry {
  name: string;
  path: string;
  isDir: boolean;
  isSymlink: boolean;
  size: number;
  mode: number;
  modeStr: string;
  modifiedAt: string;
}

export interface FileListResponse {
  path: string;
  parentPath: string | null;
  items: FileEntry[];
  total: number;
  page: number;
  pageSize: number;
}

export interface ReadResponse {
  path: string;
  content: string;
}

/** 进程信息 */
export interface ProcessInfo {
  pid: number;
  name: string;
  cmd: string;
  user: string;
  cpuPercent: number;
  memBytes: number;
  runSeconds: number;
  status: string;
}

export interface ProcessListResponse {
  items: ProcessInfo[];
  total: number;
  page: number;
  pageSize: number;
}

export interface PortInfo {
  proto: string;
  localAddress: string;
  port: number;
  state: string;
  user: string;
  pid: number | null;
  process: string | null;
}

export interface PortsResponse {
  supported: boolean;
  items: PortInfo[];
}

/** 操作日志 */
export interface LogEntry {
  id: number;
  username: string;
  module: string;
  action: string;
  detail: string;
  ip: string;
  status: string;
  durationMs: number;
  createdAt: string;
}

export interface LogListResponse {
  items: LogEntry[];
  total: number;
  page: number;
  pageSize: number;
}

/** 工具箱 */
export interface CacheTarget {
  key: string;
  label: string;
  count: number;
  sizeBytes: number;
}

export interface CachePreview {
  items: CacheTarget[];
}

export interface CacheCleanResult {
  cleaned: string[];
  freedBytes: number;
}

export interface HostEntry {
  index: number;
  ip: string;
  hostnames: string;
}

/** 应用商店 */
export interface AppParam {
  key: string;
  label: string;
  kind: string;
  default: string | null;
  options: string[];
  hint: string | null;
  readonly: boolean;
  required: boolean;
}

export interface AppMeta {
  key: string;
  name: string;
  description: string;
  category: string;
  params: AppParam[];
}

export interface AppInstall {
  id: number;
  appKey: string;
  name: string;
  createdAt: string;
  version?: string | null;
  hostPort?: number | null;
  externalAccess: boolean;
}

export interface AppInstallBody {
  key: string;
  name: string;
  params: Record<string, string>;
  externalAccess: boolean;
  composeOverride?: string;
  cpuLimit: number;
  memLimitMb: number;
  pullImage: boolean;
}

export interface PortCheckResult {
  free: boolean;
  process?: string | null;
  pid?: number | null;
}

/** 防火墙规则 */
export interface FirewallRule {
  port: string;
  proto: string;
  action: string;
  source: string;
  comment: string;
  index: number | null;
}

export interface FirewallStatus {
  manager: string;
  active: boolean;
  rules: FirewallRule[];
}

/** Docker 可用性总览 */
export interface DockerStatus {
  available: boolean;
  version: string;
  os: string;
  arch: string;
  containersTotal: number;
  containersRunning: number;
  imagesCount: number;
  networksCount: number;
  volumesCount: number;
}

export interface ContainerDto {
  id: string;
  names: string[];
  image: string;
  state: string;
  status: string;
  created: string;
}

export interface ImageDto {
  id: string;
  repoTags: string[];
  size: number;
  created: string;
}

export interface NetworkDto {
  name: string;
  id: string;
  driver: string;
  scope: string;
}

export interface VolumeDto {
  name: string;
  driver: string;
  mountpoint: string;
}

/** 依赖安装引导 */
export interface GuideInfo {
  module: string;
  available: boolean;
  packageManager: string | null;
  commands: string[];
  note: string | null;
}

/** 异步任务（安装 / 镜像拉取） */
export interface TaskState {
  id: string;
  status: string;
  lines: string[];
  createdAt: string;
}

/** 系统信息 */
export interface SystemInfo {
  version: string;
  hostname: string;
  osName: string;
  osVersion: string;
  kernel: string;
  cpuModel: string;
  cpuCores: number;
  timezone: string;
  ntp: string;
}

export interface SshStatus {
  installed: boolean;
  unit: string;
  active: boolean;
  port: number | null;
  version: string | null;
}

export interface SshSession {
  user: string;
  tty: string;
  from: string;
  time: string;
}

export interface SshLogin {
  user: string;
  from: string;
  time: string;
}

export interface InterfaceDto {
  name: string;
  ips: string[];
  mac: string | null;
}

export interface NetworkInfoDto {
  supported: boolean;
  gateway: string;
  interfaces: InterfaceDto[];
}

export interface DiskEntry {
  name: string;
  size: number;
  kind: string;
  fstype: string;
  mountpoint: string;
}

export interface TrashEntry {
  id: string;
  name: string;
  originalPath: string;
  size: number;
  trashedAt: string;
}

/** Compose 编排项目 */
export interface ComposeProject {
  name: string;
  status: string;
  running: number;
  dir: string;
  fileExists: boolean;
  /** appstore | manual */
  source: string;
  appKey?: string;
}

/** 容器实时指标快照 */
export interface ContainerStat {
  id: string;
  name: string;
  cpuPercent: number;
  memUsage: number;
  memLimit: number;
  memPercent: number;
  netRxPerSec: number;
  netTxPerSec: number;
  blkReadPerSec: number;
  blkWritePerSec: number;
}

/** Docker 守护进程配置（daemon.json） */
export interface DockerDaemonConfig {
  registryMirrors: string[];
  insecureRegistries: string[];
  ipv6: boolean;
  logRotation: boolean;
  logMaxSize: string;
  logMaxFile: number;
  iptables: boolean;
  liveRestore: boolean;
  cgroupDriver: string;
  socketPath: string;
  nvidiaRuntime: boolean;
  daemonJsonPath: string;
}

/** 本地数据库实例 */
export interface DbInstance {
  containerId: string;
  containerName: string;
  engine: string;
  version: string;
  status: string;
  hostPort: number | null;
  rootPassword: string | null;
}

export interface DbInfo {
  name: string;
  system: boolean;
  detail: string | null;
}

export interface DbBackup {
  name: string;
  size: number;
  createdAt: string;
}

export interface DbAccount {
  name: string;
  host: string | null;
  detail?: string | null;
  grants: string[];
}

/** 网站 */
export interface Website {
  id: number;
  name: string;
  domain: string;
  kind: string;
  root: string;
  proxyPass: string;
  createdAt: string;
  remarks: string;
  defaultSite: boolean;
  forceHttps: boolean;
  sslCertId: number | null;
  sslCertName: string | null;
  rewrite: string;
  denyIps: string;
  listenIpv6: boolean;
  /** 绑定的运行环境 */
  runtimeId: number | null;
  runtimeName: string | null;
}

export interface NginxStatus {
  installed: boolean;
  active: boolean;
  version: string | null;
}

/** SSL 证书（手动上传或 ACME 签发） */
export interface NginxCert {
  id: number;
  name: string;
  createdAt: string;
  /** manual | acme */
  source: string;
  /** ACME 证书域名列表 */
  domains: string[];
  issuer: string;
  notBefore: string;
  notAfter: string;
  /** http | dns（ACME 证书验证方式） */
  challenge: string;
  lastRenewedAt: string;
}

/** DNS-01 两段式：需添加的 TXT 解析记录 */
export interface DnsChallengeInfo {
  domain: string;
  txtName: string;
  txtValue: string;
}

/** DNS-01 prepare 返回：会话 id + 解析记录引导 */
export interface DnsPrepareResult {
  id: string;
  name: string;
  challenges: DnsChallengeInfo[];
}

/** 运行环境环境变量 */
export interface RuntimeEnvVar {
  key: string;
  value: string;
}

/** 运行环境（容器化应用运行时） */
export interface RuntimeEnv {
  id: number;
  name: string;
  type: string;
  version: string;
  image: string;
  sourceDir: string;
  runCmd: string;
  port: number;
  env: RuntimeEnvVar[];
  mountDirs: string[];
  restartPolicy: string;
  containerName: string;
  status: string;
  lastError: string;
  createdAt: string;
}

/** Node 已安装模块 */
export interface RuntimeModule {
  name: string;
  version: string;
}

/** 计划任务 */
export interface CronJob {
  id: number;
  name: string;
  command: string;
  schedule: string;
  enabled: boolean;
  lastRunAt: string | null;
  lastStatus: string | null;
  createdAt: string;
}

export interface CronExecution {
  id: number;
  jobId: number;
  startedAt: string;
  finishedAt: string | null;
  exitCode: number | null;
  status: string;
  outputHead: string | null;
}

/** 工具箱：DNS 配置 */
export interface DnsInfo {
  resolved: boolean;
  symlink: string | null;
  nameservers: string[];
}

/** 工具箱：Swap 状态 */
export interface SwapInfo {
  enabled: boolean;
  totalBytes: number;
  freeBytes: number;
  devices: string[];
}

/** 工具箱：时间与 NTP */
export interface TimeInfo {
  now: string;
  ntp: boolean;
  synchronized: boolean;
  servers: string[];
  timezone: string;
}

/** 工具箱：Fail2ban 状态 */
export interface Fail2banInfo {
  installed: boolean;
  active: boolean;
  boot: boolean;
  jailConfigured: boolean;
  maxretry: number;
  bantime: number;
  banned: string[];
  totalBanned: number;
}

/** 面板快照 */
export interface Snapshot {
  id: number;
  name: string;
  note: string;
  size: number;
  version: string;
  createdAt: string;
}

/** 面板自更新检查 */
export interface UpdateChangelog {
  added: string[];
  changed: string[];
  fixed: string[];
  other: string[];
}

export interface UpdateState {
  current: string;
  latest: string;
  available: boolean;
  url: string;
  publishedAt: string;
  checkedAt: string;
  changelog: UpdateChangelog;
}

/** 镜像仓库凭证 */
export interface RegistryCredential {
  id: number;
  registry: string;
  username: string;
  password: string;
  createdAt: string;
}

/** 模型账号 */
export interface ModelAccount {
  id: number;
  name: string;
  provider: string;
  baseUrl: string;
  apiKeyMasked: string;
  models: string[];
  createdAt: string;
}

/** 智能体 */
export interface Agent {
  id: number;
  name: string;
  template: string;
  version: string;
  webuiPort: number;
  gatewayToken: string;
  allowAddresses: string[];
  modelAccountId: number | null;
  model: string;
  backupModel: string;
  createdAt: string;
  status: string;
  container: string;
}
