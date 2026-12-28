import { useCallback, useEffect, useMemo, useState } from 'react';
import { Button, Card, Empty, Segmented, Space, Typography } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import type { EChartsOption } from 'echarts';
import dayjs from 'dayjs';
import Chart from '../../components/Chart';
import { dashboardApi } from '../../api/dashboard';
import type { HistoryResponse } from '../../api/types';
import { formatBytes } from '../../utils/format';

const RANGES = [
  { label: '1 小时', value: '1h' },
  { label: '6 小时', value: '6h' },
  { label: '24 小时', value: '24h' },
  { label: '7 天', value: '7d' },
];

const REFRESH_INTERVAL = 15000;

const baseGrid = { left: 48, right: 16, top: 32, bottom: 28 };

function timeAxis() {
  return {
    type: 'time' as const,
    axisLabel: {
      formatter: (value: number) => dayjs(value).format('MM-DD HH:mm'),
      hideOverlap: true,
    },
  };
}

function lineSeries(name: string, data: [number, number][], color?: string) {
  return {
    name,
    type: 'line' as const,
    showSymbol: false,
    smooth: true,
    lineStyle: { width: 1.5 },
    areaStyle: color ? { opacity: 0.12 } : undefined,
    itemStyle: color ? { color } : undefined,
    data,
  };
}

export default function MonitorPage() {
  const [range, setRange] = useState('24h');
  const [data, setData] = useState<HistoryResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [cores, setCores] = useState(1);

  useEffect(() => {
    dashboardApi
      .overview()
      .then((o) => setCores(o.cpu.cores || 1))
      .catch(() => undefined);
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setData(await dashboardApi.history(range));
    } catch {
      // 错误提示已在客户端统一处理
    } finally {
      setLoading(false);
    }
  }, [range]);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), REFRESH_INTERVAL);
    return () => clearInterval(timer);
  }, [load]);

  const points = data?.points ?? [];

  const cpuOption = useMemo<EChartsOption>(
    () => ({
      grid: baseGrid,
      tooltip: { trigger: 'axis' },
      xAxis: timeAxis(),
      // 多核累计口径：整机使用率 × 核数，可超过 100%
      yAxis: { type: 'value', min: 0, axisLabel: { formatter: '{value}%' } },
      series: [
        lineSeries(
          'CPU 使用率',
          points.map((p) => [p.ts * 1000, +(p.cpu * cores).toFixed(1)]),
          '#1677ff',
        ),
      ],
    }),
    [points, cores],
  );

  const memOption = useMemo<EChartsOption>(
    () => ({
      grid: baseGrid,
      tooltip: {
        trigger: 'axis',
        formatter: (params: unknown) => {
          const list = params as { value: [number, number] }[];
          if (!list?.length) return '';
          const [ts, percent] = list[0].value;
          const point = points.find((p) => p.ts * 1000 === ts);
          const used = point ? formatBytes(point.memUsed) : '-';
          const total = point ? formatBytes(point.memTotal) : '-';
          return `${dayjs(ts).format('MM-DD HH:mm:ss')}<br/>使用率 ${percent}%<br/>${used} / ${total}`;
        },
      },
      xAxis: timeAxis(),
      yAxis: { type: 'value', max: 100, axisLabel: { formatter: '{value}%' } },
      series: [
        lineSeries(
          '内存使用率',
          points.map((p) => [p.ts * 1000, p.memTotal > 0 ? Math.round((p.memUsed / p.memTotal) * 1000) / 10 : 0]),
          '#52c41a',
        ),
      ],
    }),
    [points],
  );

  const loadOption = useMemo<EChartsOption>(
    () => ({
      grid: baseGrid,
      tooltip: { trigger: 'axis' },
      legend: { top: 0 },
      xAxis: timeAxis(),
      yAxis: { type: 'value' },
      series: [
        lineSeries('1 分钟', points.map((p) => [p.ts * 1000, Math.round(p.load1 * 100) / 100])),
        lineSeries('5 分钟', points.map((p) => [p.ts * 1000, Math.round(p.load5 * 100) / 100])),
        lineSeries('15 分钟', points.map((p) => [p.ts * 1000, Math.round(p.load15 * 100) / 100])),
      ],
    }),
    [points],
  );

  const netOption = useMemo<EChartsOption>(
    () => ({
      grid: baseGrid,
      tooltip: {
        trigger: 'axis',
        valueFormatter: (value: unknown) => `${Math.round(Number(value) * 100) / 100} MB/s`,
      },
      legend: { top: 0 },
      xAxis: timeAxis(),
      yAxis: { type: 'value', axisLabel: { formatter: '{value} MB/s' } },
      series: [
        lineSeries(
          '接收',
          points.map((p) => [p.ts * 1000, Math.round((p.netRxRate / 1024 / 1024) * 10000) / 10000]),
          '#1677ff',
        ),
        lineSeries(
          '发送',
          points.map((p) => [p.ts * 1000, Math.round((p.netTxRate / 1024 / 1024) * 10000) / 10000]),
          '#fa8c16',
        ),
      ],
    }),
    [points],
  );

  const diskOption = useMemo<EChartsOption>(
    () => ({
      grid: baseGrid,
      tooltip: { trigger: 'axis', valueFormatter: (value: unknown) => `${value}%` },
      legend: { top: 0 },
      xAxis: timeAxis(),
      yAxis: { type: 'value', max: 100, axisLabel: { formatter: '{value}%' } },
      series: (data?.disks ?? []).map((disk, index) =>
        lineSeries(
          disk.mount,
          disk.points.map((p) => [p.ts * 1000, p.usedPercent]),
          ['#1677ff', '#52c41a', '#fa8c16', '#722ed1', '#eb2f96'][index % 5],
        ),
      ),
    }),
    [points, data],
  );

  const empty = !loading && points.length === 0;

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          主机监控
        </Typography.Title>
        <Space>
          <Segmented
            options={RANGES}
            value={range}
            onChange={(value) => setRange(value as string)}
          />
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      {empty ? (
        <Card>
          <Empty description="暂无监控数据。系统每 10 秒采样一次，请稍后刷新查看。" />
        </Card>
      ) : (
        <Space direction="vertical" size={16} style={{ width: '100%' }}>
          <Card title="CPU 使用率（%）" size="small">
            <Chart option={cpuOption} />
          </Card>
          <Card title="内存使用率（%）" size="small">
            <Chart option={memOption} />
          </Card>
          <Card title="系统负载" size="small">
            <Chart option={loadOption} />
          </Card>
          <Card title="网络速率（MB/s）" size="small">
            <Chart option={netOption} />
          </Card>
          <Card title="磁盘使用率（%）" size="small">
            <Chart option={diskOption} />
          </Card>
        </Space>
      )}
    </div>
  );
}
