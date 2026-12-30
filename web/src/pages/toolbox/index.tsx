import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  InputNumber,
  Popconfirm,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { DeleteOutlined, PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { fail2banApi, quickApi, toolboxApi } from '../../api/toolbox';
import type {
  CacheTarget,
  DnsInfo,
  Fail2banInfo,
  HostEntry,
  SwapInfo,
  TimeInfo,
} from '../../api/types';
import { formatBytes } from '../../utils/format';

function CacheTab() {
  const [items, setItems] = useState<CacheTarget[]>([]);
  const [loading, setLoading] = useState(false);
  const [cleaning, setCleaning] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await toolboxApi.cachePreview();
      setItems(res.items);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const clean = async (targets: string[]) => {
    setCleaning(true);
    try {
      const res = await toolboxApi.cacheClean(targets);
      if (res.cleaned.length) {
        message.success(
          `已清理 ${res.cleaned.length} 项，释放 ${formatBytes(res.freedBytes)}`,
        );
      } else {
        message.info('没有可清理的内容');
      }
      void load();
    } catch {
      // 已提示
    } finally {
      setCleaning(false);
    }
  };

  const columns: TableProps<CacheTarget>['columns'] = [
    { title: '清理项', dataIndex: 'label' },
    {
      title: '数量',
      dataIndex: 'count',
      width: 100,
      render: (v: number) => (v > 0 ? <Tag>{v}</Tag> : '0'),
    },
    {
      title: '占用',
      dataIndex: 'sizeBytes',
      width: 120,
      render: (v: number) => (v > 0 ? formatBytes(v) : '-'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 100,
      render: (_, row) => (
        <Popconfirm
          title={`清理「${row.label}」？`}
          onConfirm={() => void clean([row.key])}
          okText="清理"
          cancelText="取消"
          disabled={row.count === 0}
        >
          <Button type="link" size="small" disabled={row.count === 0}>
            清理
          </Button>
        </Popconfirm>
      ),
    },
  ];

  return (
    <div>
      <Space style={{ marginBottom: 12 }}>
        <Button
          type="primary"
          loading={cleaning}
          disabled={!items.some((i) => i.count > 0)}
          onClick={() => void clean(items.filter((i) => i.count > 0).map((i) => i.key))}
        >
          一键清理
        </Button>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<CacheTarget>
        rowKey="key"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
    </div>
  );
}

function HostsTab() {
  const [items, setItems] = useState<HostEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [ip, setIp] = useState('');
  const [hostnames, setHostnames] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await toolboxApi.hostsList());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const add = async () => {
    setSubmitting(true);
    try {
      await toolboxApi.hostsAdd(ip.trim(), hostnames.trim());
      message.success('已添加');
      setIp('');
      setHostnames('');
      void load();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  const remove = async (index: number) => {
    try {
      await toolboxApi.hostsDelete(index);
      message.success('已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<HostEntry>['columns'] = [
    { title: 'IP', dataIndex: 'ip', width: 160 },
    {
      title: '主机名',
      dataIndex: 'hostnames',
      render: (v: string) => <code style={{ fontSize: 12 }}>{v}</code>,
    },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title={`删除 ${row.ip} ${row.hostnames}？`}
          onConfirm={() => void remove(row.index)}
          okText="删除"
          okButtonProps={{ danger: true }}
          cancelText="取消"
        >
          <Button type="link" size="small" danger icon={<DeleteOutlined />}>
            删除
          </Button>
        </Popconfirm>
      ),
    },
  ];

  return (
    <div>
      <Space wrap style={{ marginBottom: 12 }}>
        <Input
          placeholder="IP，如 192.168.1.10"
          style={{ width: 200 }}
          value={ip}
          onChange={(e) => setIp(e.target.value)}
        />
        <Input
          placeholder="主机名，空格分隔多个"
          style={{ width: 260 }}
          value={hostnames}
          onChange={(e) => setHostnames(e.target.value)}
          onPressEnter={() => void add()}
        />
        <Button
          type="primary"
          icon={<PlusOutlined />}
          loading={submitting}
          onClick={() => void add()}
        >
          添加
        </Button>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<HostEntry>
        rowKey="index"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
    </div>
  );
}


function QuickTab() {
  const [dns, setDns] = useState<DnsInfo | null>(null);
  const [dnsText, setDnsText] = useState('');
  const [swap, setSwap] = useState<SwapInfo | null>(null);
  const [swapGb, setSwapGb] = useState(4);
  const [time, setTime] = useState<TimeInfo | null>(null);
  const [ntpOn, setNtpOn] = useState(false);
  const [ntpText, setNtpText] = useState('');
  const [setTimeText, setSetTimeText] = useState('');
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const [d, s, t] = await Promise.all([quickApi.dnsInfo(), quickApi.swapInfo(), quickApi.timeInfo()]);
      setDns(d);
      setDnsText(d.nameservers.join('\n'));
      setSwap(s);
      setTime(t);
      setNtpOn(t.ntp);
      setNtpText(t.servers.join(' '));
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const run = async (fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try {
      await fn();
      message.success(ok);
      await load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      <div>
        <div>
          <Typography.Text strong>DNS 服务器</Typography.Text>
          {dns?.resolved && (
            <Typography.Text
              type="secondary"
              style={{ marginLeft: 8, fontSize: 12 }}
            >
              当前由 systemd-resolved 管理（{dns.symlink}），修改将写入 resolved 配置
            </Typography.Text>
          )}
        </div>
        <div style={{ marginTop: 8, maxWidth: 420 }}>
          <Input.TextArea
            rows={3}
            value={dnsText}
            onChange={(e) => setDnsText(e.target.value)}
            placeholder={'223.5.5.5\n119.29.29.29'}
          />
        </div>
        <div style={{ marginTop: 8 }}>
          <Button
            type="primary"
            loading={busy}
            onClick={() =>
              void run(
                () =>
                  quickApi.dnsSet(
                    dnsText
                      .split('\n')
                      .map((x) => x.trim())
                      .filter(Boolean),
                  ),
                'DNS 已更新',
              )
            }
          >
            保存 DNS
          </Button>
        </div>
      </div>

      <div>
        <div>
          <Typography.Text strong>Swap</Typography.Text>
          {swap && (
            <Typography.Text
              type="secondary"
              style={{ marginLeft: 8, fontSize: 12 }}
            >
              {swap.enabled
                ? `已启用 ${formatBytes(swap.totalBytes)}（空闲 ${formatBytes(swap.freeBytes)}）：${swap.devices.join(', ')}`
                : '未启用'}
            </Typography.Text>
          )}
        </div>
        <Space style={{ marginTop: 8 }} wrap>
          <InputNumber
            min={1}
            max={128}
            value={swapGb}
            onChange={(v) => setSwapGb(v ?? 4)}
            addonAfter="GB"
          />
          <Button
            type="primary"
            loading={busy}
            onClick={() => void run(() => quickApi.swapCreate(swapGb), 'Swap 已创建并启用')}
          >
            创建 Swap
          </Button>
          {swap?.enabled ? (
            <Popconfirm
              title="停用所有 swap？"
              onConfirm={() => void run(() => quickApi.swapDisable(), 'Swap 已停用')}
            >
              <Button loading={busy}>停用</Button>
            </Popconfirm>
          ) : (
            <Button loading={busy} onClick={() => void run(() => quickApi.swapEnable(), 'Swap 已启用')}>
              启用
            </Button>
          )}
          <Popconfirm
            title="删除全部 swap 并停用？"
            onConfirm={() => void run(() => quickApi.swapRemove(), 'Swap 已删除')}
          >
            <Button danger loading={busy}>
              删除
            </Button>
          </Popconfirm>
        </Space>
      </div>

      <div>
        <div>
          <Typography.Text strong>时间与 NTP</Typography.Text>
          {time && (
            <Typography.Text
              type="secondary"
              style={{ marginLeft: 8, fontSize: 12 }}
            >
              {time.now}（{time.timezone}）· NTP{' '}
              {time.ntp ? (time.synchronized ? '已同步' : '已开启未同步') : '关闭'}
            </Typography.Text>
          )}
        </div>
        <Space style={{ marginTop: 8 }} wrap>
          <Typography.Text type="secondary">NTP 同步</Typography.Text>
          <Switch checked={ntpOn} onChange={setNtpOn} />
          <Input
            style={{ width: 260 }}
            value={ntpText}
            onChange={(e) => setNtpText(e.target.value)}
            placeholder="NTP 服务器，空格分隔"
          />
          <Button
            loading={busy}
            onClick={() =>
              void run(
                () =>
                  quickApi.timeSetNtp(
                    ntpOn,
                    ntpText
                      .split(/[\s,]+/)
                      .map((x) => x.trim())
                      .filter(Boolean),
                  ),
                '时间设置已保存',
              )
            }
          >
            保存 NTP
          </Button>
        </Space>
        <Space style={{ marginTop: 8 }} wrap>
          <Input
            style={{ width: 260 }}
            value={setTimeText}
            onChange={(e) => setSetTimeText(e.target.value)}
            placeholder="2026-12-30 12:00:00"
          />
          <Popconfirm
            title="手动设置系统时间？建议先关闭 NTP。"
            onConfirm={() => void run(() => quickApi.timeSet(setTimeText), '系统时间已设置')}
          >
            <Button danger loading={busy}>
              设置时间
            </Button>
          </Popconfirm>
        </Space>
      </div>
    </Space>
  );
}

function Fail2banTab() {
  const [info, setInfo] = useState<Fail2banInfo | null>(null);
  const [maxretry, setMaxretry] = useState(5);
  const [bantime, setBantime] = useState(600);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const i = await fail2banApi.info();
      setInfo(i);
      setMaxretry(i.maxretry);
      setBantime(i.bantime);
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const run = async (fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try {
      await fn();
      message.success(ok);
      await load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  if (info && !info.installed) {
    return (
      <Space direction="vertical">
        <Typography.Text>
          未检测到 fail2ban。安装后将自动配置 sshd jail（默认 5 次失败封禁 600 秒）。
        </Typography.Text>
        <Button type="primary" loading={busy} onClick={() => void run(() => fail2banApi.install(), 'Fail2ban 已安装并启动')}>
          安装 Fail2ban
        </Button>
      </Space>
    );
  }

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      <Space wrap>
        <Tag color={info?.active ? 'green' : 'default'}>{info?.active ? '服务运行中' : '服务停止'}</Tag>
        <Tag color={info?.boot ? 'blue' : 'default'}>{info?.boot ? '开机自启' : '未自启'}</Tag>
        <Button loading={busy} onClick={() => void run(() => fail2banApi.action('start'), '已启动')}>
          启动
        </Button>
        <Button loading={busy} onClick={() => void run(() => fail2banApi.action('stop'), '已停止')}>
          停止
        </Button>
        <Button loading={busy} onClick={() => void run(() => fail2banApi.action('restart'), '已重启')}>
          重启
        </Button>
        <Button loading={busy} onClick={() => void run(() => fail2banApi.action('enable'), '已设为自启')}>
          自启
        </Button>
        <Button loading={busy} onClick={() => void run(() => fail2banApi.action('disable'), '已取消自启')}>
          取消自启
        </Button>
        <Button icon={<ReloadOutlined />} onClick={() => void load()}>
          刷新
        </Button>
      </Space>

      <Space wrap>
        <InputNumber
          min={1}
          max={100}
          value={maxretry}
          onChange={(v) => setMaxretry(v ?? 5)}
          addonBefore="失败次数"
        />
        <InputNumber
          min={60}
          max={2592000}
          step={60}
          value={bantime}
          onChange={(v) => setBantime(v ?? 600)}
          addonBefore="封禁秒数"
        />
        <Button
          type="primary"
          loading={busy}
          onClick={() => void run(() => fail2banApi.config(maxretry, bantime), '配置已保存并重启')}>
          保存配置
        </Button>
      </Space>

      <div>
        <Typography.Text strong>
          封禁列表（{info?.banned.length ?? 0}）
        </Typography.Text>
        <Table
          rowKey={(r) => r.ip}
          size="small"
          style={{ marginTop: 8, maxWidth: 560 }}
          dataSource={(info?.banned ?? []).map((ip) => ({ ip }))}
          pagination={false}
          columns={[
            { title: 'IP', dataIndex: 'ip' },
            {
              title: '操作',
              key: 'op',
              render: (_, r: { ip: string }) => (
                <Popconfirm
                  title={`解封 ${r.ip}？`}
                  onConfirm={() => void run(() => fail2banApi.unban(r.ip), '已解封')}
                >
                  <Button type="link" size="small">
                    解封
                  </Button>
                </Popconfirm>
              ),
            },
          ]}
          locale={{ emptyText: '暂无封禁 IP' }}
        />
      </div>
    </Space>
  );
}

export default function ToolboxPage() {
  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          工具箱
        </Typography.Title>
      </div>
      <Tabs
        items={[
          { key: 'cache', label: '缓存清理', children: <CacheTab /> },
          { key: 'hosts', label: 'Hosts', children: <HostsTab /> },
          { key: 'quick', label: '快速设置', children: <QuickTab /> },
          { key: 'fail2ban', label: 'Fail2ban', children: <Fail2banTab /> },
        ]}
      />
    </div>
  );
}
