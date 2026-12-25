import { useCallback, useEffect, useState } from 'react';
import { Alert, Button, Card, Space, Table, Tag, Typography } from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { systemApi } from '../../api/system';
import type { InterfaceDto, NetworkInfoDto } from '../../api/types';
import PortTable from '../../components/PortTable';

export default function NetworkPage() {
  const [info, setInfo] = useState<NetworkInfoDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [portVersion, setPortVersion] = useState(0);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setInfo(await systemApi.network());
      setPortVersion((v) => v + 1);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const columns: TableProps<InterfaceDto>['columns'] = [
    { title: '接口', dataIndex: 'name', width: 140, render: (v: string) => <strong>{v}</strong> },
    {
      title: 'IP 地址',
      dataIndex: 'ips',
      render: (ips: string[]) => (
        <Space size={4} wrap>
          {ips.length ? ips.map((ip) => <Tag key={ip}>{ip}</Tag>) : '-'}
        </Space>
      ),
    },
    { title: 'MAC', dataIndex: 'mac', width: 170, render: (v: string | null) => v ?? '-' },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          网络管理
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>
      {info && !info.supported ? (
        <Alert type="info" showIcon message="当前系统暂不支持网络信息查看（仅支持 Linux）" />
      ) : (
        <Space direction="vertical" size={16} style={{ width: '100%' }}>
          {info && (
            <Card size="small">
              <Typography.Text>
                默认网关：<Tag color="blue">{info.gateway || '-'}</Tag>
              </Typography.Text>
            </Card>
          )}
          <Card title="网络接口" size="small">
            <Table<InterfaceDto>
              rowKey="name"
              size="middle"
              loading={loading}
              columns={columns}
              dataSource={info?.interfaces ?? []}
              pagination={false}
            />
          </Card>
          <Card title="端口占用" size="small">
            <PortTable version={portVersion} />
          </Card>
        </Space>
      )}
    </div>
  );
}
