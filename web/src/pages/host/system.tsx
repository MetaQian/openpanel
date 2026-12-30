import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  InputNumber,
  Popconfirm,
  Space,
  Switch,
  Tabs,
  Typography,
  message,
} from 'antd';
import { quickApi } from '../../api/toolbox';
import type { DnsInfo, SwapInfo, TimeInfo } from '../../api/types';
import { formatBytes } from '../../utils/format';

/** 主机系统设置：DNS / Swap / 时间与 NTP */
export default function SystemPage() {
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
      const [d, s, t] = await Promise.all([
        quickApi.dnsInfo(),
        quickApi.swapInfo(),
        quickApi.timeInfo(),
      ]);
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

  const dnsSection = (
    <div style={{ maxWidth: 560 }}>
          <Typography.Text strong>DNS 服务器</Typography.Text>
          {dns?.resolved && (
            <Typography.Text
              type="secondary"
              style={{ display: 'block', fontSize: 12, marginTop: 4 }}
            >
              当前由 systemd-resolved 管理（{dns.symlink}），修改将写入 resolved 配置
            </Typography.Text>
          )}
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
  );

  const swapSection = (
    <div style={{ maxWidth: 560 }}>
          <Space size={8} style={{ display: 'flex' }} wrap>
            <Typography.Text strong>Swap</Typography.Text>
            {swap && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {swap.enabled
                  ? `已启用 ${formatBytes(swap.totalBytes)}（空闲 ${formatBytes(swap.freeBytes)}）：${swap.devices.join(', ')}`
                  : '未启用'}
              </Typography.Text>
            )}
          </Space>
          <Space style={{ display: 'flex', marginTop: 8 }} wrap>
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
  );

  const timeSection = (
    <div style={{ maxWidth: 560 }}>
          <Space size={8} style={{ display: 'flex' }} wrap>
            <Typography.Text strong>时间与 NTP</Typography.Text>
            {time && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {time.now}（{time.timezone}）· NTP{' '}
                {time.ntp ? (time.synchronized ? '已同步' : '已开启未同步') : '关闭'}
              </Typography.Text>
            )}
          </Space>
          <Space style={{ display: 'flex', marginTop: 8 }} wrap>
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
          <Space style={{ display: 'flex', marginTop: 8 }} wrap>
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
  );

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          系统设置
        </Typography.Title>
      </div>
      <Tabs
        tabPosition="left"
        items={[
          { key: 'dns', label: 'DNS 服务器', children: dnsSection },
          { key: 'swap', label: 'Swap', children: swapSection },
          { key: 'time', label: '时间与 NTP', children: timeSection },
        ]}
      />
    </div>
  );
}
