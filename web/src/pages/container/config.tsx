import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Input,
  Popconfirm,
  Radio,
  Space,
  Switch,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import { SaveOutlined, ThunderboltOutlined } from '@ant-design/icons';
import DockerGate from '../../components/DockerGate';
import { dockerApi } from '../../api/docker';
import type { DockerDaemonConfig } from '../../api/types';

function Row({
  label,
  children,
  hint,
}: {
  label: string;
  children: React.ReactNode;
  hint?: React.ReactNode;
}) {
  return (
    <div style={{ display: 'flex', gap: 16, marginBottom: 22 }}>
      <div
        style={{
          width: 130,
          flexShrink: 0,
          paddingTop: 5,
          fontSize: 13,
          textAlign: 'right',
          color: '#1f2329',
        }}
      >
        {label}
      </div>
      <div style={{ flex: 1, maxWidth: 620 }}>
        {children}
        {hint && (
          <div style={{ fontSize: 12, color: '#8a919f', marginTop: 6, lineHeight: 1.7 }}>
            {hint}
          </div>
        )}
      </div>
    </div>
  );
}

function Inner() {
  const [cfg, setCfg] = useState<DockerDaemonConfig | null>(null);
  const [saving, setSaving] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [tab, setTab] = useState('basic');
  const [rawText, setRawText] = useState('');
  const [rawSaving, setRawSaving] = useState(false);

  const load = useCallback(async () => {
    try {
      setCfg(await dockerApi.config());
    } catch {
      // 已提示
    }
  }, []);

  const loadRaw = useCallback(async () => {
    try {
      const r = await dockerApi.rawConfig();
      setRawText(r.raw);
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const save = async () => {
    if (!cfg) return;
    setSaving(true);
    try {
      await dockerApi.saveConfig(cfg);
      message.success('已保存，重启 Docker 后生效');
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const saveRaw = async () => {
    setRawSaving(true);
    try {
      await dockerApi.saveRawConfig(rawText);
      message.success('全部配置已保存，重启 Docker 后生效');
    } catch {
      // 已提示
    } finally {
      setRawSaving(false);
    }
  };

  const restart = async () => {
    setRestarting(true);
    try {
      await dockerApi.restartDocker();
      message.success('Docker 已重启，配置生效');
      void load();
    } catch {
      // 已提示
    } finally {
      setRestarting(false);
    }
  };

  const setList = (key: 'registryMirrors' | 'insecureRegistries', text: string) => {
    if (!cfg) return;
    setCfg({
      ...cfg,
      [key]: text.split('\n').map((s) => s.trim()).filter(Boolean),
    });
  };

  if (!cfg) {
    return (
      <div style={{ padding: 60, textAlign: 'center' }}>
        <Typography.Text type="secondary">加载中...</Typography.Text>
      </div>
    );
  }

  const basicContent = (
    <>
      <Row
        label="镜像加速"
        hint="优先使用加速地址执行镜像拉取操作，每行一个 URL；留空取消镜像加速"
      >
        <Input.TextArea
          rows={4}
          placeholder={'https://mirror.example.com'}
          value={cfg.registryMirrors.join('\n')}
          onChange={(e) => setList('registryMirrors', e.target.value)}
        />
      </Row>

      <Row
        label="私有仓库"
        hint="非 HTTPS / 自签名证书的仓库地址（insecure-registries），每行一个"
      >
        <Input.TextArea
          rows={3}
          placeholder={'registry.internal:5000'}
          value={cfg.insecureRegistries.join('\n')}
          onChange={(e) => setList('insecureRegistries', e.target.value)}
        />
      </Row>

      <Row label="IPv6" hint="启用 Docker 的 IPv6 支持">
        <Switch checked={cfg.ipv6} onChange={(v) => setCfg({ ...cfg, ipv6: v })} />
      </Row>

      <Row
        label="日志切割"
        hint="限制单个容器日志文件大小与个数，防止日志占满磁盘"
      >
        <Space>
          <Switch
            checked={cfg.logRotation}
            onChange={(v) => setCfg({ ...cfg, logRotation: v })}
          />
          <Input
            style={{ width: 110 }}
            disabled={!cfg.logRotation}
            value={cfg.logMaxSize}
            onChange={(e) => setCfg({ ...cfg, logMaxSize: e.target.value })}
            addonBefore="单文件"
          />
          <Input
            style={{ width: 110 }}
            disabled={!cfg.logRotation}
            value={String(cfg.logMaxFile)}
            onChange={(e) => setCfg({ ...cfg, logMaxFile: Number(e.target.value) || 0 })}
            addonBefore="保留"
          />
        </Space>
      </Row>

      <Row
        label="iptables"
        hint="Docker 对 iptables 规则的自动配置（关闭后端口映射需自行管理）"
      >
        <Switch checked={cfg.iptables} onChange={(v) => setCfg({ ...cfg, iptables: v })} />
      </Row>

      <Row
        label="Live restore"
        hint="允许 Docker 守护进程意外停机或崩溃时保留正在运行的容器状态"
      >
        <Switch
          checked={cfg.liveRestore}
          onChange={(v) => setCfg({ ...cfg, liveRestore: v })}
        />
      </Row>

      <Row
        label="Cgroup Driver"
        hint="切换后需重启 Docker；与 systemd 不一致时部分功能（如资源限制）可能异常"
      >
        <Radio.Group
          value={cfg.cgroupDriver}
          onChange={(e) => setCfg({ ...cfg, cgroupDriver: e.target.value })}
        >
          <Radio value="cgroupfs">cgroupfs</Radio>
          <Radio value="systemd">systemd</Radio>
        </Radio.Group>
      </Row>

      <Row label="Socket 路径" hint="Docker 守护进程与客户端之间的通信通道（只读）">
        <Input disabled value={cfg.socketPath} />
      </Row>

      <Row label="NVIDIA GPU 支持" hint="只读探测：是否安装了 NVIDIA 容器运行时">
        <Tag color={cfg.nvidiaRuntime ? 'green' : 'default'}>
          {cfg.nvidiaRuntime ? '已检测到运行时' : '未检测到'}
        </Tag>
      </Row>

      <Space style={{ marginTop: 8 }}>
        <Button
          type="primary"
          icon={<SaveOutlined />}
          loading={saving}
          onClick={() => void save()}
        >
          保存配置
        </Button>
        <Popconfirm
          title="重启 Docker？"
          description="重启期间无法管理容器；开启 live-restore 时运行中的容器不受影响"
          onConfirm={() => void restart()}
        >
          <Button icon={<ThunderboltOutlined />} loading={restarting}>
            重启 Docker 生效
          </Button>
        </Popconfirm>
      </Space>
    </>
  );

  const rawContent = (
    <div>
      <Input.TextArea
        rows={22}
        spellCheck={false}
        value={rawText}
        onChange={(e) => setRawText(e.target.value)}
        style={{
          fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
          fontSize: 12,
        }}
      />
      <Space style={{ marginTop: 12 }}>
        <Button
          type="primary"
          icon={<SaveOutlined />}
          loading={rawSaving}
          onClick={() => void saveRaw()}
        >
          保存全部配置
        </Button>
        <Typography.Text type="secondary" style={{ fontSize: 12 }}>
          直接编辑 daemon.json（保存前校验 JSON），重启 Docker 后生效
        </Typography.Text>
      </Space>
    </div>
  );

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          容器配置
        </Typography.Title>
        <Space>
          <Tag>{cfg.daemonJsonPath}</Tag>
        </Space>
      </div>

      <Card>
        <Tabs
          activeKey={tab}
          onChange={(k) => {
            setTab(k);
            if (k === 'raw') {
              void loadRaw();
            } else {
              void load();
            }
          }}
          items={[
            { key: 'basic', label: '基础配置', children: basicContent },
            { key: 'raw', label: '全部配置', children: rawContent },
          ]}
        />
      </Card>
    </div>
  );
}

export default function ContainerConfigPage() {
  return (
    <DockerGate>
      {() => <Inner />}
    </DockerGate>
  );
}
