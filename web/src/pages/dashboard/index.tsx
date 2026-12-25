import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Col,
  Descriptions,
  Divider,
  Progress,
  Result,
  Row,
  Space,
  Statistic,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { dashboardApi } from '../../api/dashboard';
import type { Overview } from '../../api/types';
import { formatBytes, formatUptime, usageStatus } from '../../utils/format';

export default function DashboardPage() {
  const [data, setData] = useState<Overview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lastUpdated, setLastUpdated] = useState<dayjs.Dayjs | null>(null);

  const load = useCallback(async () => {
    try {
      const overview = await dashboardApi.overview();
      setData(overview);
      setError(null);
      setLastUpdated(dayjs());
    } catch (e) {
      setError(e instanceof Error ? e.message : '加载失败');
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), 5000);
    return () => clearInterval(timer);
  }, [load]);

  if (error && !data) {
    return (
      <Result
        status="error"
        title="无法加载系统概览"
        subTitle={error}
        extra={
          <Button type="primary" icon={<ReloadOutlined />} onClick={() => void load()}>
            重试
          </Button>
        }
      />
    );
  }

  if (!data) {
    return (
      <div style={{ textAlign: 'center', padding: '120px 0' }}>
        <Typography.Text type="secondary">正在加载系统数据...</Typography.Text>
      </div>
    );
  }

  const { host, cpu, memory, disks, network } = data;
  const primaryDisk = disks.length
    ? disks.reduce((a, b) => (b.usagePercent > a.usagePercent ? b : a))
    : null;
  const topInterfaces = [...network.interfaces]
    .sort((a, b) => b.received + b.transmitted - (a.received + a.transmitted))
    .slice(0, 5);

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          首页
        </Typography.Title>
        <Space>
          {lastUpdated && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              更新于 {lastUpdated.format('HH:mm:ss')} · 每 5 秒自动刷新
            </Typography.Text>
          )}
          <Button icon={<ReloadOutlined />} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      <Row gutter={[16, 16]}>
        <Col xs={24} sm={12} xl={6}>
          <Card title="CPU" extra={<Tag color="blue">{cpu.cores} 核</Tag>}>
            <Statistic value={cpu.usagePercent} precision={1} suffix="%" />
            <Progress
              percent={cpu.usagePercent}
              showInfo={false}
              status={usageStatus(cpu.usagePercent)}
            />
            <div className="metric-sub">
              负载均值 {cpu.loadAvg.map((v) => v.toFixed(2)).join(' / ')}
            </div>
            <Tooltip title={cpu.model}>
              <div className="metric-sub ellipsis">{cpu.model || '未知型号'}</div>
            </Tooltip>
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card title="内存" extra={<Tag>{formatBytes(memory.total)}</Tag>}>
            <Statistic value={memory.usagePercent} precision={1} suffix="%" />
            <Progress
              percent={memory.usagePercent}
              showInfo={false}
              status={usageStatus(memory.usagePercent)}
            />
            <div className="metric-sub">
              已用 {formatBytes(memory.used)} / 共 {formatBytes(memory.total)}
            </div>
            {memory.swapTotal > 0 && (
              <div className="metric-sub">
                Swap {formatBytes(memory.swapUsed)} / {formatBytes(memory.swapTotal)}
              </div>
            )}
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card title="磁盘" extra={<Tag>{disks.length} 个分区</Tag>}>
            {primaryDisk ? (
              <>
                <Statistic value={primaryDisk.usagePercent} precision={1} suffix="%" />
                <Progress
                  percent={primaryDisk.usagePercent}
                  showInfo={false}
                  status={usageStatus(primaryDisk.usagePercent)}
                />
                <div className="metric-sub">
                  {primaryDisk.mountPoint} · {formatBytes(primaryDisk.used)} /{' '}
                  {formatBytes(primaryDisk.total)}
                </div>
                {disks
                  .filter((d) => d !== primaryDisk)
                  .slice(0, 2)
                  .map((d) => (
                    <div className="disk-row" key={d.mountPoint}>
                      <span className="ellipsis" style={{ flex: 1 }}>
                        {d.mountPoint}
                      </span>
                      <span>
                        {d.usagePercent.toFixed(1)}% · {formatBytes(d.used)}
                      </span>
                    </div>
                  ))}
              </>
            ) : (
              <Typography.Text type="secondary">未检测到磁盘</Typography.Text>
            )}
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card title="运行时间" extra={<Tag color="success">在线</Tag>}>
            <div style={{ fontSize: 24, fontWeight: 600, padding: '8px 0' }}>
              {formatUptime(host.uptimeSeconds)}
            </div>
            <div className="metric-sub">
              启动于 {host.bootTime ? dayjs(host.bootTime).format('YYYY-MM-DD HH:mm') : '-'}
            </div>
            <div className="metric-sub">
              采集于 {dayjs(data.collectedAt).format('HH:mm:ss')}
            </div>
          </Card>
        </Col>
      </Row>

      <Row gutter={[16, 16]} style={{ marginTop: 16 }}>
        <Col xs={24} lg={14}>
          <Card title="服务器信息">
            <Descriptions
              column={{ xs: 1, sm: 2 }}
              size="small"
              items={[
                { key: 'hostname', label: '主机名', children: host.hostname || '-' },
                {
                  key: 'os',
                  label: '操作系统',
                  children: `${host.osName} ${host.osVersion}`.trim(),
                },
                { key: 'kernel', label: '内核版本', children: host.kernelVersion || '-' },
                {
                  key: 'cpu',
                  label: '处理器',
                  children: `${cpu.model || '未知'}（${cpu.cores} 核）`,
                },
                {
                  key: 'boot',
                  label: '启动时间',
                  children: host.bootTime ? dayjs(host.bootTime).format('YYYY-MM-DD HH:mm:ss') : '-',
                },
                { key: 'version', label: '面板版本', children: 'v0.1.0 (Phase 0)' },
              ]}
            />
          </Card>
        </Col>
        <Col xs={24} lg={10}>
          <Card
            title="网络流量"
            extra={
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {network.interfaces.length} 个接口
              </Typography.Text>
            }
          >
            <Row gutter={16}>
              <Col span={12}>
                <Statistic
                  title="总接收"
                  value={formatBytes(network.totalReceived)}
                  valueStyle={{ fontSize: 20 }}
                />
              </Col>
              <Col span={12}>
                <Statistic
                  title="总发送"
                  value={formatBytes(network.totalTransmitted)}
                  valueStyle={{ fontSize: 20 }}
                />
              </Col>
            </Row>
            <Divider style={{ margin: '12px 0' }} />
            {topInterfaces.map((iface) => (
              <div className="net-row" key={iface.name}>
                <Typography.Text strong style={{ fontSize: 13 }}>
                  {iface.name}
                </Typography.Text>
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  ↓ {formatBytes(iface.received)} · ↑ {formatBytes(iface.transmitted)}
                </Typography.Text>
              </div>
            ))}
          </Card>
        </Col>
      </Row>
    </div>
  );
}
