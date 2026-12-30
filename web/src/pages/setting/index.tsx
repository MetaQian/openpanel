import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Button,
  Card,
  Descriptions,
  Input,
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
  const navigate = useNavigate();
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
          <Space wrap>
            <Tag color="blue">当前 v{info?.version ?? '?'}</Tag>
            {updateInfo && (
              <Tag color={updateInfo.available ? 'orange' : 'green'}>
                {updateInfo.available ? `有新版本 v${updateInfo.latest}` : '已是最新'}
              </Tag>
            )}
            {updateInfo?.checkedAt && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                上次检查：{updateInfo.checkedAt}
              </Typography.Text>
            )}
            <Button size="small" loading={checking} onClick={() => void doCheck()}>
              检查更新
            </Button>
            {updateInfo?.available && (
              <Button size="small" type="primary" onClick={() => navigate('/update')}>
                查看更新详情
              </Button>
            )}
          </Space>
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
