/** 占位页元信息：路径 -> 标题与描述 */
export interface PageMeta {
  title: string;
  desc: string;
}

export const pageMeta: Record<string, PageMeta> = {
  '/host/network': { title: '网络管理', desc: '查看网卡与 IP 地址，管理路由' },
  '/host/disk': { title: '磁盘管理', desc: '查看磁盘与分区，执行分区、格式化与挂载' },
  '/host/ssh': { title: 'SSH 管理', desc: '配置 SSH 服务，查看活动会话与登录日志' },
  '/container/compose': { title: '编排', desc: '通过 Docker Compose 管理应用栈' },
  '/website/sites': { title: '网站', desc: '创建与管理网站、反向代理与运行环境' },
  '/website/ssl': { title: 'SSL 证书', desc: '申请、上传与续签 SSL 证书' },
  '/website/runtime': { title: '运行环境', desc: '管理 PHP、Node.js、Go、Python、Java 等运行环境' },
  '/database/mysql': { title: 'MySQL 管理', desc: '数据库、账号、备份与性能管理' },
  '/database/postgresql': { title: 'PostgreSQL 管理', desc: '数据库、账号、备份与性能管理' },
  '/database/redis': { title: 'Redis 管理', desc: '实例状态、参数与持久化管理' },
  '/database/mongodb': { title: 'MongoDB 管理', desc: '数据库、账号与备份管理' },
  '/appstore': { title: '应用商店', desc: '一键安装常用开源应用与服务' },
  '/cronjob': { title: '计划任务', desc: '定期执行脚本、备份与日志切割任务' },
  '/toolbox': { title: '工具箱', desc: '进程守护、病毒扫描、缓存清理等实用工具' },
  '/setting': { title: '面板设置', desc: '面板基本信息、安全设置与关于' },
};
