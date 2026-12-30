import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  DatePicker,
  Input,
  InputNumber,
  Popconfirm,
  Select,
  Space,
  Switch,
  Tabs,
  Typography,
  message,
} from 'antd';
import { quickApi } from '../../api/toolbox';
import type { DnsInfo, SwapInfo, TimeInfo } from '../../api/types';
import dayjs from 'dayjs';
import { formatBytes } from '../../utils/format';


const NTP_PRESETS = [
  { value: 'ntp.aliyun.com', label: 'ntp.aliyun.com（阿里云）' },
  { value: 'ntp.tencent.com', label: 'ntp.tencent.com（腾讯云）' },
  { value: 'ntp.ntsc.ac.cn', label: 'ntp.ntsc.ac.cn（国家授时中心）' },
  { value: 's2m.time.edu.cn', label: 's2m.time.edu.cn（清华）' },
  { value: 'time.cloudflare.com', label: 'time.cloudflare.com（Cloudflare）' },
  { value: 'pool.ntp.org', label: 'pool.ntp.org（NTP 项目）' },
  { value: 'time.google.com', label: 'time.google.com（Google）' },
];

/** 主机系统设置：DNS / Swap / 时间与 NTP */
export default function SystemPage() {
  const [dns, setDns] = useState<DnsInfo | null>(null);
  const [dnsText, setDnsText] = useState('');
  const [swap, setSwap] = useState<SwapInfo | null>(null);
  const [swapGb, setSwapGb] = useState(4);
  const [time, setTime] = useState<TimeInfo | null>(null);
  const [ntpOn, setNtpOn] = useState(false);
  const [ntpServers, setNtpServers] = useState<string[]>([]);
  const [setTimeValue, setSetTimeValue] = useState<dayjs.Dayjs | null>(null);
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
      setNtpServers(t.servers);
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

  const rowLabel = (text: string) => (
    <Typography.Text style={{ width: 80, flexShrink: 0 }}>{text}</Typography.Text>
  );

  const timeSection = (
    <div style={{ maxWidth: 560 }}>
      {time && (
        <Typography.Text type="secondary" style={{ fontSize: 12 }}>
          当前时间 {time.now}（{time.timezone}）· NTP{' '}
          {time.ntp ? (time.synchronized ? '已同步' : '已开启未同步') : '关闭'}
        </Typography.Text>
      )}
      <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 16 }}>
        {rowLabel('NTP 同步')}
        <Switch checked={ntpOn} onChange={setNtpOn} />
      </div>
      {ntpOn && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 12 }}>
          {rowLabel('NTP 服务器')}
        <Select
          mode="tags"
          style={{ width: 380 }}
          value={ntpServers}
          onChange={setNtpServers}
          options={NTP_PRESETS}
          placeholder="选择或输入 NTP 服务器"
          tokenSeparators={[',', ' ']}
        />
        <Button
          loading={busy}
          onClick={() =>
            void run(
              () =>
                quickApi.timeSetNtp(ntpOn, ntpServers),
              '时间设置已保存',
            )
          }
        >
          保存 NTP
        </Button>
      </div>
      )}
      <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 12 }}>
        {rowLabel('手动时间')}
        <DatePicker
          showTime
          style={{ width: 300 }}
          format="YYYY-MM-DD HH:mm:ss"
          value={setTimeValue}
          onChange={setSetTimeValue}
          placeholder="选择或输入，如 2026-12-30 14:30:00"
        />
        <Popconfirm
          title="手动设置系统时间？建议先关闭 NTP 同步。"
          onConfirm={() =>
            setTimeValue &&
            void run(
              () =>
                quickApi.timeSet(setTimeValue.format('YYYY-MM-DD HH:mm:ss')),
              '系统时间已设置',
            )
          }
        >
          <Button danger loading={busy} disabled={!setTimeValue}>
            设置时间
          </Button>
        </Popconfirm>
      </div>
      <Typography.Text
        type="secondary"
        style={{ display: 'block', fontSize: 12, marginTop: 12, maxWidth: 480 }}
      >
        提示：NTP 同步开启时系统会自动校准时间，手动设置仅建议离线环境临时校正使用；
        设置后若 NTP 仍开启，下次同步会覆盖手动值。
      </Typography.Text>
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
        items={[
          { key: 'dns', label: 'DNS 服务器', children: dnsSection },
          { key: 'swap', label: 'Swap', children: swapSection },
          { key: 'time', label: '时间与 NTP', children: timeSection },
        ]}
      />
    </div>
  );
}
