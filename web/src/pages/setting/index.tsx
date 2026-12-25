import { useCallback, useEffect, useState } from 'react';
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
import type { SystemInfo } from '../../api/types';

export default function SettingPage() {
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [hostname, setHostname] = useState('');
  const [timezone, setTimezone] = useState('');
  const [savingHost, setSavingHost] = useState(false);
  const [savingTz, setSavingTz] = useState(false);

  const load = useCallback(async () => {
    try {
      const data = await systemApi.info();
      setInfo(data);
      setHostname(data.hostname);
      setTimezone(data.timezone);
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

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
      </Space>
    </div>
  );
}
