import { useCallback, useEffect, useMemo, useState } from 'react';
import { Button, Card, Empty, Segmented, Space, Typography } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import type { EChartsOption } from 'echarts';
import dayjs from 'dayjs';
import Chart from '../../components/Chart';
import {
  cpuTrendOption,
  loadTrendOption,
  memTrendOption,
  netTrendOption,
} from '../../components/trendCharts';
import { dashboardApi } from '../../api/dashboard';
import type { HistoryResponse } from '../../api/types';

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

  // 与首页共用同一套趋势图样式/口径
  const cpuOption = useMemo<EChartsOption>(
    () => cpuTrendOption(points, cores, range),
    [points, cores, range],
  );
  const memOption = useMemo<EChartsOption>(() => memTrendOption(points, range), [points, range]);
  const loadOption = useMemo<EChartsOption>(() => loadTrendOption(points, range), [points, range]);
  const netOption = useMemo<EChartsOption>(() => netTrendOption(points, range), [points, range]);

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
