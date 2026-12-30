import { lazy, Suspense, type ReactElement } from 'react';
import { Spin } from 'antd';
import { Navigate, Route, Routes } from 'react-router-dom';
import BasicLayout from './layouts/BasicLayout';
import LoginPage from './pages/login';
import DashboardPage from './pages/dashboard';
import FilesPage from './pages/files';
import ProcessPage from './pages/process';
import FirewallPage from './pages/firewall';
import LogPage from './pages/log';
import ToolboxPage from './pages/toolbox';
import AppStorePage from './pages/appstore';
import NetworkPage from './pages/network';
import DiskPage from './pages/disk';
import SshPage from './pages/ssh';
import SettingPage from './pages/setting';
import UsersPage from './pages/users';
import ContainerOverviewPage from './pages/container/overview';
import ContainersPage from './pages/container/containers';
import ImagesPage from './pages/container/images';
import NetworksPage from './pages/container/networks';
import VolumesPage from './pages/container/volumes';
import ComposePage from './pages/container/compose';
import ContainerConfigPage from './pages/container/config';
import DatabasePage from './pages/database';
import CronJobPage from './pages/cronjob';
import TerminalPage from './pages/container/terminal';
import SitesPage from './pages/website/sites';
import SslPage from './pages/website/ssl';
import RuntimePage from './pages/website/runtime';
import ResolvedPage from './pages/placeholder';
import SystemPage from './pages/host/system';
import SnapshotPage from './pages/snapshot';
import AgentPage from './pages/agent';
import RegistriesPage from './pages/container/registries';
import UpdatePage from './pages/update';
import { useAuthStore } from './stores/auth';

// 监控页引入 echarts，懒加载以减小首屏体积
const MonitorPage = lazy(() => import('./pages/monitor'));

function PageFallback() {
  return (
    <div style={{ padding: 96, textAlign: 'center' }}>
      <Spin size="large" />
    </div>
  );
}

function RequireAuth({ children }: { children: ReactElement }) {
  const token = useAuthStore((s) => s.token);
  if (!token) {
    return <Navigate to="/login" replace />;
  }
  return children;
}

export default function App() {
  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />
      <Route
        path="/"
        element={
          <RequireAuth>
            <BasicLayout />
          </RequireAuth>
        }
      >
        <Route index element={<DashboardPage />} />
        <Route
          path="host/monitor"
          element={
            <Suspense fallback={<PageFallback />}>
              <MonitorPage />
            </Suspense>
          }
        />
        <Route path="host/files" element={<FilesPage />} />
        <Route path="host/process" element={<ProcessPage />} />
        <Route path="host/firewall" element={<FirewallPage />} />
        <Route path="host/network" element={<NetworkPage />} />
        <Route path="host/disk" element={<DiskPage />} />
        <Route path="host/ssh" element={<SshPage />} />
        <Route path="host/system" element={<SystemPage />} />
        <Route path="snapshot" element={<SnapshotPage />} />
        <Route path="agent" element={<AgentPage />} />
        <Route path="container/registries" element={<RegistriesPage />} />
        <Route path="update" element={<UpdatePage />} />
        <Route path="log" element={<LogPage />} />
        <Route path="container/overview" element={<ContainerOverviewPage />} />
        <Route path="container/containers" element={<ContainersPage />} />
        <Route path="container/images" element={<ImagesPage />} />
        <Route path="container/networks" element={<NetworksPage />} />
        <Route path="container/config" element={<ContainerConfigPage />} />
        <Route path="database" element={<DatabasePage />} />
        <Route path="database/mysql" element={<DatabasePage engine="mysql" />} />
        <Route path="database/postgresql" element={<DatabasePage engine="postgres" />} />
        <Route path="database/redis" element={<DatabasePage engine="redis" />} />
        <Route path="database/mongodb" element={<DatabasePage engine="mongodb" />} />
        <Route path="container/volumes" element={<VolumesPage />} />
        <Route path="container/compose" element={<ComposePage />} />
        <Route path="container/terminal" element={<TerminalPage />} />
        <Route path="website/sites" element={<SitesPage />} />
        <Route path="website/ssl" element={<SslPage />} />
        <Route path="website/runtime" element={<RuntimePage />} />
        <Route path="cronjob" element={<CronJobPage />} />
        <Route path="toolbox" element={<ToolboxPage />} />
        <Route path="appstore" element={<AppStorePage />} />
        <Route path="setting" element={<SettingPage />} />
        <Route path="users" element={<UsersPage />} />
        <Route path="*" element={<ResolvedPage />} />
      </Route>
    </Routes>
  );
}
