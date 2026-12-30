import { useEffect, useMemo, useState } from 'react';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';
import { Avatar, Badge, Button, Dropdown, Layout, Menu, Space, Tag } from 'antd';
import type { MenuProps } from 'antd';
import {
  CloudServerOutlined,
  LogoutOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  UserOutlined,
} from '@ant-design/icons';
import { menuItems } from '../config/menu';
import { useAuthStore } from '../stores/auth';

const { Sider, Header, Content } = Layout;

export default function BasicLayout() {
  const [panelVersion, setPanelVersion] = useState('');
  const [hasUpdate, setHasUpdate] = useState(false);

  useEffect(() => {
    const fetchVersion = () =>
      fetch('/api/v1/health')
        .then((r) => r.json())
        .then((d) => setPanelVersion(d.version || ''))
        .catch(() => setPanelVersion(''));
    const fetchUpdate = () =>
      fetch('/api/v1/system/update/state', {
        headers: useAuthStore.getState().token
          ? { Authorization: `Bearer ${useAuthStore.getState().token}` }
          : {},
      })
        .then((r) => (r.ok ? r.json() : null))
        .then((d) => setHasUpdate(!!d?.available))
        .catch(() => undefined);
    fetchVersion();
    fetchUpdate();
    const t = setInterval(fetchUpdate, 600000);
    return () => clearInterval(t);
  }, []);

  const [collapsed, setCollapsed] = useState(false);
  const location = useLocation();
  const navigate = useNavigate();
  const user = useAuthStore((s) => s.user);
  const logout = useAuthStore((s) => s.logout);

  const defaultOpenKeys = useMemo(() => {
    const segments = location.pathname.split('/').filter(Boolean);
    return segments.length > 1 ? [`/${segments[0]}`] : [];
  }, [location.pathname]);

  // 非管理员不显示用户管理入口
  const visibleMenu = useMemo(() => {
    if (user?.role === 'admin') return menuItems;
    return menuItems.filter((m) => (m as { key?: string }).key !== '/users');
  }, [user]);

  const userMenu: MenuProps['items'] = [
    { key: 'logout', icon: <LogoutOutlined />, label: '退出登录' },
  ];

  const handleUserMenu: MenuProps['onClick'] = ({ key }) => {
    if (key === 'logout') {
      void logout().then(() => navigate('/login', { replace: true }));
    }
  };

  return (
    <Layout style={{ height: '100vh', overflow: 'hidden' }}>
      <Sider
        trigger={null}
        collapsible
        collapsed={collapsed}
        width={216}
        theme="dark"
        style={{ height: '100vh', overflow: 'hidden', display: 'flex', flexDirection: 'column' }}
      >
        <div className="layout-logo">
          <CloudServerOutlined style={{ fontSize: 22, flexShrink: 0 }} />
          {!collapsed && 'OpenPanel'}
        </div>
        {/* 菜单独立滚动，不随右侧内容联动；高度=视口-logo(56px) */}
        <div
          className="sider-scroll"
          style={{ height: 'calc(100vh - 56px)', overflowY: 'auto', overflowX: 'hidden' }}
        >
          <Menu
            theme="dark"
            mode="inline"
            selectedKeys={[location.pathname]}
            defaultOpenKeys={defaultOpenKeys}
            items={visibleMenu}
            onClick={({ key }) => navigate(key)}
            style={{ borderInlineEnd: 'none' }}
          />
        </div>
      </Sider>
      <Layout style={{ height: '100vh', overflow: 'hidden' }}>
        <Header className="layout-header" style={{ flexShrink: 0 }}>
          <Button
            type="text"
            icon={collapsed ? <MenuUnfoldOutlined /> : <MenuFoldOutlined />}
            onClick={() => setCollapsed((v) => !v)}
          />
          <Space size="middle">
            {panelVersion && (
              <Badge dot={hasUpdate} offset={[2, -2]}>
                <Tag
                  color="processing"
                  style={hasUpdate ? { cursor: 'pointer' } : undefined}
                  onClick={hasUpdate ? () => navigate('/update') : undefined}
                >
                  v{panelVersion}
                </Tag>
              </Badge>
            )}
            <Dropdown menu={{ items: userMenu, onClick: handleUserMenu }}>
              <Space style={{ cursor: 'pointer' }}>
                <Avatar size="small" style={{ backgroundColor: '#1677ff' }} icon={<UserOutlined />} />
                <span>{user?.nickname || user?.username || '管理员'}</span>
              </Space>
            </Dropdown>
          </Space>
        </Header>
        <Content className="layout-content" style={{ overflowY: 'auto' }}>
          <Outlet />
        </Content>
      </Layout>
    </Layout>
  );
}
