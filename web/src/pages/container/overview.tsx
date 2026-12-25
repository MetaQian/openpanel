import { Card, Col, Row, Space, Statistic, Tag, Typography } from 'antd';
import {
  CloudServerOutlined,
  DatabaseOutlined,
  HddOutlined,
  PartitionOutlined,
} from '@ant-design/icons';
import DockerGate from '../../components/DockerGate';
import type { DockerStatus } from '../../api/types';

export default function ContainerOverviewPage() {
  return (
    <DockerGate>
      {(status: DockerStatus) => (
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
        </div>
      )}
    </DockerGate>
  );
}
