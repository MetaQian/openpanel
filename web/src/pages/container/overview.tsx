import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Col,
  Empty,
  Progress,
  Row,
  Space,
  Statistic,
  Table,
  Tag,
  Typography,
} from 'antd';
import type { TableProps } from 'antd';
import {
  CloudServerOutlined,
  DatabaseOutlined,
  HddOutlined,
  PartitionOutlined,
  ReloadOutlined,
} from '@ant-design/icons';
import DockerGate from '../../components/DockerGate';
import { dockerApi } from '../../api/docker';
import { dashboardApi } from '../../api/dashboard';
import type { ContainerStat, DockerStatus } from '../../api/types';
import { formatBytes } from '../../utils/format';

function Inner({ status }: { status: DockerStatus }) {
  const [stats, setStats] = useState<ContainerStat[]>([]);
  const [host, setHost] = useState({ cores: 1, memTotal: 1 });
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [s, o] = await Promise.all([dockerApi.stats(), dashboardApi.overview()]);
      setStats(s);
      setHost({ cores: o.cpu.cores, memTotal: o.memory.total });
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    const t = setInterval(() => void load(), 5000);
    return () => clearInterval(t);
  }, [load]);

  const totalCpu = stats.reduce((a, b) => a + b.cpuPercent, 0);
  const totalMem = stats.reduce((a, b) => a + b.memUsage, 0);
  const cpuHostPct = Math.round((totalCpu / host.cores) * 10) / 10;
  const memHostPct =
    host.memTotal > 0 ? Math.round((totalMem / host.memTotal) * 1000) / 10 : 0;

  const columns: TableProps<ContainerStat>['columns'] = [
    {
      title: '容器',
      dataIndex: 'name',
      render: (v: string) => <strong>{v}</strong>,
    },
    {
      title: 'CPU',
      dataIndex: 'cpuPercent',
      width: 200,
      render: (v: number) => (
        <Progress
          percent={Math.min(100, v)}
          size="small"
          strokeColor="#3370ff"
          format={() => `${v}%`}
        />
      ),
    },
    {
      title: '内存',
      dataIndex: 'memPercent',
      width: 220,
      render: (v: number, row) => (
        <>
          <Progress
            percent={Math.min(100, v)}
            size="small"
            strokeColor={v > 80 ? '#fa8c16' : '#2ea121'}
            format={() => `${v}%`}
          />
          <div style={{ fontSize: 12, color: '#646a73' }}>
            {formatBytes(row.memUsage)} / {formatBytes(row.memLimit)}
          </div>
        </>
      ),
    },
    {
      title: '网络（每秒）',
      key: 'net',
      width: 200,
      render: (_, row) => (
        <span style={{ fontSize: 12 }}>
          ↓ {formatBytes(row.netRxPerSec)}/s&nbsp;&nbsp;↑ {formatBytes(row.netTxPerSec)}/s
        </span>
      ),
    },
    {
      title: '块 IO（每秒）',
      key: 'blk',
      width: 200,
      render: (_, row) => (
        <span style={{ fontSize: 12 }}>
          读 {formatBytes(row.blkReadPerSec)}/s&nbsp;&nbsp;写 {formatBytes(row.blkWritePerSec)}/s
        </span>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          容器概览
        </Typography.Title>
        <Space>
          <Tag color="blue">Docker {status.version}</Tag>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            {status.os} / {status.arch}
          </Typography.Text>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      <Row gutter={[16, 16]}>
        <Col xs={24} sm={12} xl={6}>
          <Card>
            <Statistic
              title="运行中容器"
              value={status.containersRunning}
              suffix={`/ ${status.containersTotal}`}
              prefix={<CloudServerOutlined />}
            />
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card>
            <Statistic title="镜像" value={status.imagesCount} prefix={<HddOutlined />} />
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card>
            <Statistic title="网络" value={status.networksCount} prefix={<PartitionOutlined />} />
          </Card>
        </Col>
        <Col xs={24} sm={12} xl={6}>
          <Card>
            <Statistic title="存储卷" value={status.volumesCount} prefix={<DatabaseOutlined />} />
          </Card>
        </Col>
      </Row>

      <Row gutter={[16, 16]} style={{ marginTop: 16 }}>
        <Col xs={24} md={12}>
          <Card
            size="small"
            title="容器 CPU 负载"
            extra={
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {stats.length} 个运行中
              </Typography.Text>
            }
          >
            <Space size={24} align="center">
              <Progress
                type="circle"
                size={96}
                percent={Math.min(100, cpuHostPct)}
                format={() => `${cpuHostPct}%`}
                strokeColor="#3370ff"
              />
              <div style={{ fontSize: 12, color: '#646a73', lineHeight: 1.9 }}>
                容器合计 {Math.round(totalCpu * 10) / 10}%（单核口径）
                <br />
                折合 {host.cores} 核容量的 {cpuHostPct}%
              </div>
            </Space>
          </Card>
        </Col>
        <Col xs={24} md={12}>
          <Card size="small" title="容器内存占用">
            <Space size={24} align="center">
              <Progress
                type="circle"
                size={96}
                percent={Math.min(100, memHostPct)}
                format={() => `${memHostPct}%`}
                strokeColor="#2ea121"
              />
              <div style={{ fontSize: 12, color: '#646a73', lineHeight: 1.9 }}>
                容器合计 {formatBytes(totalMem)}
                <br />
                占主机内存 {formatBytes(host.memTotal)} 的 {memHostPct}%
              </div>
            </Space>
          </Card>
        </Col>
      </Row>

      <Card
        size="small"
        title="容器实时使用"
        style={{ marginTop: 16 }}
        extra={
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            每 5 秒自动刷新
          </Typography.Text>
        }
      >
        <Table
          rowKey="id"
          size="small"
          loading={loading && !stats.length}
          columns={columns}
          dataSource={[...stats].sort((a, b) => b.memUsage - a.memUsage)}
          pagination={false}
          locale={{
            emptyText: (
              <Empty description="暂无运行中的容器" image={Empty.PRESENTED_IMAGE_SIMPLE} />
            ),
          }}
        />
      </Card>
    </div>
  );
}

export default function ContainerOverviewPage() {
  return (
    <DockerGate>{(status: DockerStatus) => <Inner status={status} />}</DockerGate>
  );
}
