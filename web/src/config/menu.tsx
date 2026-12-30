import type { MenuProps } from 'antd';
import {
  CloudSyncOutlined,
  RobotOutlined,
  ClockCircleOutlined,
  CloudServerOutlined,
  DashboardOutlined,
  DatabaseOutlined,
  DesktopOutlined,
  FileTextOutlined,
  GlobalOutlined,
  SettingOutlined,
  ShopOutlined,
  TeamOutlined,
  ToolOutlined,
} from '@ant-design/icons';

type MenuItem = Required<MenuProps>['items'][number];

/** 侧边栏菜单树（key 即路由路径） */
export const menuItems: MenuItem[] = [
  { key: '/', icon: <DashboardOutlined />, label: '首页' },
  {
    key: '/host',
    icon: <DesktopOutlined />,
    label: '主机',
    children: [
      { key: '/host/monitor', label: '监控' },
      { key: '/host/files', label: '文件' },
      { key: '/host/process', label: '进程' },
      { key: '/host/firewall', label: '防火墙' },
      { key: '/host/network', label: '网络' },
      { key: '/host/disk', label: '磁盘' },
      { key: '/host/ssh', label: 'SSH 管理' },
      { key: '/host/system', label: '系统设置' },
    ],
  },
  {
    key: '/container',
    icon: <CloudServerOutlined />,
    label: '容器',
    children: [
      { key: '/container/overview', label: '概览' },
      { key: '/container/containers', label: '容器' },
      { key: '/container/images', label: '镜像' },
      { key: '/container/compose', label: '编排' },
      { key: '/container/volumes', label: '存储卷' },
      { key: '/container/networks', label: '网络' },
      { key: '/container/config', label: '配置' },
      { key: '/container/registries', label: '仓库凭证' },
    ],
  },
  {
    key: '/website',
    icon: <GlobalOutlined />,
    label: '网站',
    children: [
      { key: '/website/sites', label: '网站' },
      { key: '/website/ssl', label: 'SSL 证书' },
      { key: '/website/runtime', label: '运行环境' },
    ],
  },
  {
    key: '/database',
    icon: <DatabaseOutlined />,
    label: '数据库',
    children: [
      { key: '/database/mysql', label: 'MySQL' },
      { key: '/database/postgresql', label: 'PostgreSQL' },
      { key: '/database/redis', label: 'Redis' },
      { key: '/database/mongodb', label: 'MongoDB' },
    ],
  },
  { key: '/appstore', icon: <ShopOutlined />, label: '应用商店' },
  { key: '/cronjob', icon: <ClockCircleOutlined />, label: '计划任务' },
  { key: '/toolbox', icon: <ToolOutlined />, label: '工具箱' },
  { key: '/snapshot', icon: <CloudSyncOutlined />, label: '快照备份' },
  { key: '/agent', icon: <RobotOutlined />, label: '智能体' },
  { key: '/log', icon: <FileTextOutlined />, label: '日志' },
  { key: '/users', icon: <TeamOutlined />, label: '用户管理' },
  { key: '/setting', icon: <SettingOutlined />, label: '面板设置' },
];
