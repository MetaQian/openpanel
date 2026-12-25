/** 字节数格式化 */
export function formatBytes(bytes: number, digits = 2): string {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value.toFixed(i === 0 ? 0 : digits)} ${units[i]}`;
}

/** 运行时长格式化（秒 -> 中文） */
export function formatUptime(seconds: number): string {
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (d > 0) return `${d} 天 ${h} 小时`;
  if (h > 0) return `${h} 小时 ${m} 分`;
  return `${m} 分钟`;
}

/** 百分比进度条状态色 */
export function usageStatus(percent: number): 'normal' | 'active' | 'exception' {
  if (percent > 85) return 'exception';
  if (percent > 60) return 'active';
  return 'normal';
}

/** 进程运行时长格式化（秒 -> 中文短格式） */
export function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds} 秒`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`;
  return formatUptime(seconds);
}
