import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Descriptions,
  Input,
  Popconfirm,
  Space,
  Tag,
  Typography,
  message,
} from 'antd';
import { SaveOutlined } from '@ant-design/icons';
import { systemApi } from '../../api/system';
import { updateApi } from '../../api/update';
import type { UpdateState } from '../../api/types';
import { appstoreApi } from '../../api/appstore';
import { authApi } from '../../api/auth';
import type { SystemInfo } from '../../api/types';

export default function SettingPage() {
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [hostname, setHostname] = useState('');
  const [timezone, setTimezone] = useState('');
  const [savingHost, setSavingHost] = useState(false);
  const [savingTz, setSavingTz] = useState(false);
  const [registryUrl, setRegistryUrl] = useState('');
  const [savingReg, setSavingReg] = useState(false);
  const [pwdOld, setPwdOld] = useState('');
  const [pwdNew, setPwdNew] = useState('');
  const [pwdConfirm, setPwdConfirm] = useState('');
  const [savingPwd, setSavingPwd] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateState | null>(null);
  const [checking, setChecking] = useState(false);
  const [updating, setUpdating] = useState(false);

  const doCheck = async () => {
    setChecking(true);
    try {
      setUpdateInfo(await updateApi.check());
    } catch {
      // 已提示
    } finally {
      setChecking(false);
    }
  };

  const doUpdate = async () => {
    setUpdating(true);
    try {
      await updateApi.run();
      message.loading({ content: '更新中，面板即将重启…', key: 'update', duration: 0 });
      const current = updateInfo?.current ?? '';
      for (let i = 0; i < 60; i += 1) {
        await new Promise((r) => setTimeout(r, 2000));
        try {
          const res = await fetch('/api/v1/health');
          if (res.ok) {
            const d = await res.json();
            if (d.version && d.version !== current) {
              message.success({ content: '更新完成', key: 'update' });
              window.location.reload();
              return;
            }
          }
        } catch {
          // 重启期间忽略
        }
      }
      message.warning({ content: '面板暂未恢复，请稍后手动刷新', key: 'update' });
      setUpdating(false);
    } catch {
      // 已提示
      setUpdating(false);
    }
  };

  const savePwd = async () => {
    if (pwdNew !== pwdConfirm) {
      message.warning('两次输入的新密码不一致');
      return;
    }
    setSavingPwd(true);
    try {
      await authApi.changePassword({ oldPassword: pwdOld, newPassword: pwdNew });
      message.success('密码已修改');
      setPwdOld('');
      setPwdNew('');
      setPwdConfirm('');
    } catch {
      // 已提示
    } finally {
      setSavingPwd(false);
    }
  };

  const load = useCallback(async () => {
    try {
      const data = await systemApi.info();
      setInfo(data);
      setHostname(data.hostname);
      setTimezone(data.timezone);
      const reg = await appstoreApi.getRegistry();
      setRegistryUrl(reg.url);
      try {
        setUpdateInfo(await updateApi.state());
      } catch {
        // 更新状态读取失败不影响其他设置
      }
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const saveRegistry = async () => {
    setSavingReg(true);
    try {
      const res = await appstoreApi.setRegistry(registryUrl.trim());
      if (res.synced) {
        message.success('线上仓库地址已保存，并已同步一次');
      } else {
        message.warning(`地址已保存，但同步失败：${res.error ?? '未知错误'}（下次同步会重试）`);
      }
      void load();
    } catch {
      // 已提示
    } finally {
      setSavingReg(false);
    }
  };

  const saveHostname = async () => {
    const name = hostname.trim();
    if (!name || name === info?.hostname) return;
    setSavingHost(true);
    try {
      await systemApi.setHostname(name);
      message.success('主机名已修改');
      void load();
    } catch {
      // 已提示
    } finally {
      setSavingHost(false);
    }
  };

  const saveTimezone = async () => {
    const tz = timezone.trim();
    if (!tz || tz === info?.timezone) return;
    setSavingTz(true);
    try {
      await systemApi.setTimezone(tz);
      message.success('时区已修改');
      void load();
    } catch {
      // 已提示
    } finally {
      setSavingTz(false);
    }
  };

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          面板设置
        </Typography.Title>
      </div>
      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Card title="版本与更新" size="small">
          <Space wrap style={{ marginBottom: updateInfo ? 12 : 0 }}>
            <Tag color="blue">当前 v{info?.version ?? '?'}</Tag>
            {updateInfo && (
              <Tag color={updateInfo.available ? 'orange' : 'green'}>
                {updateInfo.available ? `最新版本 v${updateInfo.latest}` : '已是最新'}
              </Tag>
            )}
            <Button size="small" loading={checking} onClick={() => void doCheck()}>
              检查更新
            </Button>
            {updateInfo?.checkedAt && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                上次检查：{updateInfo.checkedAt}
              </Typography.Text>
            )}
            {updateInfo?.available && (
              <Popconfirm
                title="立即更新？面板将在文件替换后自动重启。"
                onConfirm={() => void doUpdate()}
                okText="更新"
                cancelText="取消"
              >
                <Button size="small" type="primary" loading={updating}>
                  立即更新
                </Button>
              </Popconfirm>
            )}
          </Space>
          {updateInfo && (updateInfo.changelog.added.length || updateInfo.changelog.changed.length || updateInfo.changelog.fixed.length || updateInfo.changelog.other.length) > 0 && (
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              {updateInfo.changelog.added.length > 0 && (
                <div>
                  <Tag color="green">新增</Tag>
                  <ul style={{ margin: '4px 0 0', paddingLeft: 20 }}>
                    {updateInfo.changelog.added.map((x, i) => (
                      <li key={i}>{x}</li>
                    ))}
                  </ul>
                </div>
              )}
              {updateInfo.changelog.changed.length > 0 && (
                <div>
                  <Tag color="blue">修改</Tag>
                  <ul style={{ margin: '4px 0 0', paddingLeft: 20 }}>
                    {updateInfo.changelog.changed.map((x, i) => (
                      <li key={i}>{x}</li>
                    ))}
                  </ul>
                </div>
              )}
              {updateInfo.changelog.fixed.length > 0 && (
                <div>
                  <Tag color="orange">修复</Tag>
                  <ul style={{ margin: '4px 0 0', paddingLeft: 20 }}>
                    {updateInfo.changelog.fixed.map((x, i) => (
                      <li key={i}>{x}</li>
                    ))}
                  </ul>
                </div>
              )}
              {updateInfo.changelog.other.length > 0 && (
                <div>
                  <Tag>其他</Tag>
                  <ul style={{ margin: '4px 0 0', paddingLeft: 20 }}>
                    {updateInfo.changelog.other.map((x, i) => (
                      <li key={i}>{x}</li>
                    ))}
                  </ul>
                </div>
              )}
            </Space>
          )}
        </Card>
        <Card title="系统信息" size="small">
          <Descriptions
            column={{ xs: 1, sm: 2 }}
            size="small"
            items={[
              { key: 'os', label: '操作系统', children: `${info?.osName ?? ''} ${info?.osVersion ?? ''}`.trim() || '-' },
              { key: 'kernel', label: '内核版本', children: info?.kernel || '-' },
              { key: 'cpu', label: '处理器', children: `${info?.cpuModel ?? ''}（${info?.cpuCores ?? 0} 核）` },
              {
                key: 'ntp',
                label: '时间同步',
                children: <Tag color={info?.ntp === 'yes' ? 'green' : 'orange'}>{info?.ntp || '未知'}</Tag>,
              },
            ]}
          />
        </Card>
        <Card title="主机名" size="small">
          <Space wrap>
            <Input
              style={{ width: 260 }}
              value={hostname}
              onChange={(e) => setHostname(e.target.value)}
              onPressEnter={() => void saveHostname()}
            />
            <Button
              type="primary"
              icon={<SaveOutlined />}
              loading={savingHost}
              onClick={() => void saveHostname()}
            >
              保存主机名
            </Button>
          </Space>
        </Card>
        <Card title="时区" size="small">
          <Space wrap>
            <Input
              style={{ width: 260 }}
              placeholder="如 Asia/Shanghai"
              value={timezone}
              onChange={(e) => setTimezone(e.target.value)}
              onPressEnter={() => void saveTimezone()}
            />
            <Button
              type="primary"
              icon={<SaveOutlined />}
              loading={savingTz}
              onClick={() => void saveTimezone()}
            >
              保存时区
            </Button>
          </Space>
        </Card>
        <Card title="线上应用仓库" size="small">
          <Space wrap>
            <Input
              style={{ width: 420 }}
              placeholder="https://registry.example.com"
              value={registryUrl}
              onChange={(e) => setRegistryUrl(e.target.value)}
              onPressEnter={() => void saveRegistry()}
            />
            <Button
              type="primary"
              icon={<SaveOutlined />}
              loading={savingReg}
              onClick={() => void saveRegistry()}
            >
              保存
            </Button>
          </Space>
          <div style={{ marginTop: 8, fontSize: 12, color: '#646a73' }}>
            应用商店从该地址同步应用信息（打开商店及每 10 分钟自动同步）；留空则仅用内置模板。
            仓库源码见 openpanel-apps-registry。
          </div>
        </Card>
        <Card title="修改密码" size="small">
          <Space wrap>
            <Input.Password
              style={{ width: 200 }}
              placeholder="原密码"
              value={pwdOld}
              onChange={(e) => setPwdOld(e.target.value)}
            />
            <Input.Password
              style={{ width: 200 }}
              placeholder="新密码"
              value={pwdNew}
              onChange={(e) => setPwdNew(e.target.value)}
            />
            <Input.Password
              style={{ width: 200 }}
              placeholder="确认新密码"
              value={pwdConfirm}
              onChange={(e) => setPwdConfirm(e.target.value)}
            />
            <Button
              type="primary"
              icon={<SaveOutlined />}
              loading={savingPwd}
              onClick={() => void savePwd()}
            >
              保存
            </Button>
          </Space>
          <div style={{ marginTop: 8, fontSize: 12, color: '#646a73' }}>
            修改仅影响当前账号的登录密码，已登录的其他会话在令牌过期前仍有效。
          </div>
        </Card>
      </Space>
    </div>
  );
}
