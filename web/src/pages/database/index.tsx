import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Checkbox,
  Drawer,
  Empty,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Tooltip,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import {
  CopyOutlined,
  DownloadOutlined,
  EyeInvisibleOutlined,
  EyeOutlined,
  PlusOutlined,
  RollbackOutlined,
  ReloadOutlined,
  SaveOutlined,
} from '@ant-design/icons';
import { dbApi } from '../../api/db';
import type { DbAccount, DbBackup, DbInfo, DbInstance } from '../../api/types';
import { formatBytes } from '../../utils/format';

const ENGINE_COLOR: Record<string, string> = {
  mysql: 'orange',
  postgres: 'blue',
  redis: 'red',
  mongodb: 'green',
};

const ENGINE_LABEL: Record<string, string> = {
  mysql: 'MySQL',
  postgres: 'PostgreSQL',
  redis: 'Redis',
  mongodb: 'MongoDB',
};

/** MySQL 字符集 → 可选排序规则 */
const CHARSET_COLLATIONS: Record<string, string[]> = {
  utf8mb4: ['utf8mb4_unicode_ci', 'utf8mb4_general_ci', 'utf8mb4_0900_ai_ci', 'utf8mb4_bin'],
  utf8mb3: ['utf8mb3_unicode_ci', 'utf8mb3_general_ci'],
  latin1: ['latin1_swedish_ci'],
  gbk: ['gbk_chinese_ci'],
  gb18030: ['gb18030_chinese_ci'],
  ascii: ['ascii_general_ci'],
  utf16: ['utf16_unicode_ci'],
  utf32: ['utf32_unicode_ci'],
};

function ManageDrawer({
  instance,
  onClose,
}: {
  instance: DbInstance;
  onClose: () => void;
}) {
  const [dbs, setDbs] = useState<DbInfo[]>([]);
  const [backups, setBackups] = useState<DbBackup[]>([]);
  const [accounts, setAccounts] = useState<DbAccount[]>([]);
  const [acctName, setAcctName] = useState('');
  const [acctPwd, setAcctPwd] = useState('');
  const [acctHost, setAcctHost] = useState('');
  const [acctGrant, setAcctGrant] = useState<string | undefined>(undefined);
  const [newName, setNewName] = useState('');
  const [dbCharset, setDbCharset] = useState('utf8mb4');
  const [dbCollation, setDbCollation] = useState('utf8mb4_unicode_ci');
  const [busy, setBusy] = useState(false);
  const [showPwd, setShowPwd] = useState(false);
  const [editAcct, setEditAcct] = useState<DbAccount | null>(null);
  const [editPwd, setEditPwd] = useState('');
  const [editGrants, setEditGrants] = useState<string[]>([]);
  const [editSaving, setEditSaving] = useState(false);

  const hasAccounts =
    instance.engine === 'mysql' ||
    instance.engine === 'postgres' ||
    instance.engine === 'redis';

  const load = useCallback(async () => {
    try {
      const [d, b, a] = await Promise.all([
        dbApi.listDbs(instance.containerId),
        dbApi.backups(instance.containerId),
        hasAccounts
          ? dbApi.accounts(instance.containerId)
          : Promise.resolve<DbAccount[]>([]),
      ]);
      setDbs(d);
      setBackups(b);
      setAccounts(a);
    } catch {
      // 已提示
    }
  }, [instance.containerId, hasAccounts]);

  useEffect(() => {
    void load();
  }, [load]);

  const create = async () => {
    const name = newName.trim();
    if (!name) return;
    setBusy(true);
    try {
      await dbApi.createDb(instance.containerId, name, {
        charset: dbCharset,
        collation: dbCollation,
      });
      message.success(`数据库 ${name} 已创建`);
      setNewName('');
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const drop = async (name: string) => {
    setBusy(true);
    try {
      await dbApi.dropDb(instance.containerId, name);
      message.success(`数据库 ${name} 已删除`);
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const backup = async () => {
    setBusy(true);
    try {
      const b = await dbApi.backup(instance.containerId);
      message.success(`备份完成：${b.name}`);
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const createAccount = async () => {
    const name = acctName.trim();
    if (!name || !acctPwd) {
      message.warning('请填写账号名和密码');
      return;
    }
    setBusy(true);
    try {
      await dbApi.createAccount(instance.containerId, {
        name,
        password: acctPwd,
        host: instance.engine === 'mysql' && acctHost.trim() ? acctHost.trim() : undefined,
        grantDb: acctGrant,
      });
      message.success(`账号 ${name} 已创建`);
      setAcctName('');
      setAcctPwd('');
      setAcctHost('');
      setAcctGrant(undefined);
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const dropAccount = async (name: string, host: string | null) => {
    setBusy(true);
    try {
      await dbApi.dropAccount(instance.containerId, name, host);
      message.success(`账号 ${name} 已删除`);
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const openEdit = async (acct: DbAccount) => {
    setEditAcct(acct);
    setEditPwd('');
    if (instance.engine === 'mysql') {
      try {
        setEditGrants(await dbApi.grants(instance.containerId, acct.name, acct.host));
      } catch {
        setEditGrants([]);
      }
    } else {
      setEditGrants([]);
    }
  };

  const saveEdit = async () => {
    if (!editAcct) return;
    if (!editPwd) {
      message.warning('请输入新密码');
      return;
    }
    setEditSaving(true);
    try {
      await dbApi.updateAccount(instance.containerId, editAcct.name, {
        password: editPwd,
        host: editAcct.host ?? undefined,
        grantDbs: instance.engine === 'mysql' ? editGrants : undefined,
      });
      message.success('账号已更新');
      setEditAcct(null);
      void load();
    } catch {
      // 已提示
    } finally {
      setEditSaving(false);
    }
  };

  const restoreBackup = async (name: string) => {
    setBusy(true);
    try {
      await dbApi.restore(instance.containerId, name);
      message.success('恢复完成');
      void load();
    } catch {
      // 已提示
    } finally {
      setBusy(false);
    }
  };

  const dbColumns: TableProps<DbInfo>['columns'] = [
    {
      title: '数据库',
      dataIndex: 'name',
      render: (v: string, row) => (
        <Space>
          <strong>{v}</strong>
          {row.system && <Tag>系统</Tag>}
        </Space>
      ),
    },
    { title: '信息', dataIndex: 'detail', render: (v: string | null) => v ?? '-' },
    {
      title: '',
      key: 'op',
      width: 90,
      render: (_, row) =>
        row.system || instance.engine === 'redis' ? null : (
          <Popconfirm
            title={`删除数据库 ${row.name}？`}
            description="此操作不可恢复"
            onConfirm={() => void drop(row.name)}
          >
            <Button danger size="small" loading={busy}>
              删除
            </Button>
          </Popconfirm>
        ),
    },
  ];

  return (
    <Drawer
      title={`${ENGINE_LABEL[instance.engine] ?? instance.engine} · ${instance.containerName}`}
      open
      onClose={onClose}
      destroyOnHidden
      width={780}
    >
      {instance.rootPassword && (
        <Card size="small" style={{ marginBottom: 16 }}>
          <Space>
            <Typography.Text type="secondary">root 密码</Typography.Text>
            <Input
              style={{ width: 260 }}
              value={showPwd ? instance.rootPassword : '••••••••'}
              readOnly
            />
            <Button
              icon={showPwd ? <EyeInvisibleOutlined /> : <EyeOutlined />}
              onClick={() => setShowPwd((v) => !v)}
            />
            <Button
              icon={<CopyOutlined />}
              onClick={() => {
                void navigator.clipboard.writeText(instance.rootPassword ?? '');
                message.success('密码已复制');
              }}
            />
          </Space>
        </Card>
      )}

      <Card
        size="small"
        title={instance.engine === 'redis' ? 'Keyspace' : '数据库列表'}
        extra={
          instance.engine !== 'redis' && (
            <Space>
              <Input
                style={{ width: 180 }}
                placeholder="新数据库名"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                onPressEnter={() => void create()}
              />
                {instance.engine === 'mysql' && (
                  <>
                    <Select
                      style={{ width: 110 }}
                      value={dbCharset}
                      onChange={(v) => {
                        setDbCharset(v);
                        setDbCollation(CHARSET_COLLATIONS[v]?.[0] ?? '');
                      }}
                      options={Object.keys(CHARSET_COLLATIONS).map((c) => ({
                        value: c,
                        label: c,
                      }))}
                    />
                    <Select
                      style={{ width: 170 }}
                      value={dbCollation}
                      onChange={(v) => setDbCollation(v)}
                      options={(CHARSET_COLLATIONS[dbCharset] ?? []).map((c) => ({
                        value: c,
                        label: c,
                      }))}
                    />
                  </>
                )}
              <Button
                type="primary"
                icon={<PlusOutlined />}
                loading={busy}
                onClick={() => void create()}
              >
                创建
              </Button>
            </Space>
          )
        }
      >
        <Table
          rowKey="name"
          size="small"
          columns={dbColumns}
          dataSource={dbs}
          pagination={false}
          locale={{ emptyText: <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无" /> }}
        />
      </Card>

      {hasAccounts && (
        <Card
          size="small"
          title="账号"
          style={{ marginTop: 16 }}
        >
          <Space wrap style={{ marginBottom: 12 }}>
              <Input
                style={{ width: 120 }}
                placeholder="账号名"
                value={acctName}
                onChange={(e) => setAcctName(e.target.value)}
              />
              <Input.Password
                style={{ width: 140 }}
                placeholder="密码"
                value={acctPwd}
                onChange={(e) => setAcctPwd(e.target.value)}
              />
              {instance.engine === 'mysql' && (
                <Input
                  style={{ width: 100 }}
                  placeholder="host %"
                  value={acctHost}
                  onChange={(e) => setAcctHost(e.target.value)}
                />
              )}
              {instance.engine !== 'redis' && (
                <Select
                  style={{ width: 140 }}
                  placeholder="授权库(可选)"
                  allowClear
                  value={acctGrant}
                  onChange={(v) => setAcctGrant(v)}
                  options={dbs
                    .filter((d) => !d.system)
                    .map((d) => ({ value: d.name, label: d.name }))}
                />
              )}
              <Button
                type="primary"
                icon={<PlusOutlined />}
                loading={busy}
                onClick={() => void createAccount()}
              >
                创建
              </Button>
            </Space>
          <Table
            rowKey={(r) => `${r.name}@${r.host ?? ''}`}
            size="small"
            dataSource={accounts}
            pagination={false}
            columns={[
              { title: '账号', dataIndex: 'name' },
              {
                title: 'host',
                dataIndex: 'host',
                width: 140,
                render: (v: string | null) => v ?? '-',
              },
              {
                title: '授权库',
                dataIndex: 'grants',
                render: (v: string[]) =>
                  v && v.length ? (
                    <Space size={4} wrap>
                      {v.map((g) => (
                        <Tag key={g} color="blue">
                          {g}
                        </Tag>
                      ))}
                    </Space>
                  ) : (
                    '-'
                  ),
              },
              ...(instance.engine === 'redis'
                ? [
                    {
                      title: 'ACL 配置',
                      dataIndex: 'detail',
                      render: (v: string | null) =>
                        v ? (
                          <Typography.Text
                            type="secondary"
                            style={{ fontSize: 12 }}
                          >
                            {v}
                          </Typography.Text>
                        ) : (
                          '-'
                        ),
                    },
                  ]
                : []),
              {
                title: '',
                key: 'op',
                width: 140,
                render: (_, row) => (
                  <Space size={4}>
                    <Button size="small" onClick={() => void openEdit(row)}>
                      修改
                    </Button>
                    <Popconfirm
                      title={`删除账号 ${row.name}？`}
                      description="此操作不可恢复"
                      onConfirm={() => void dropAccount(row.name, row.host)}
                    >
                      <Button danger size="small" loading={busy}>
                        删除
                      </Button>
                    </Popconfirm>
                  </Space>
                ),
              },
            ]}
            locale={{ emptyText: <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无账号" /> }}
          />
        </Card>
      )}

      <Card
        size="small"
        title="备份"
        style={{ marginTop: 16 }}
        extra={
          <Button icon={<SaveOutlined />} loading={busy} onClick={() => void backup()}>
            立即备份
          </Button>
        }
      >
        <Table
          rowKey="name"
          size="small"
          dataSource={backups}
          pagination={false}
          columns={[
            { title: '文件', dataIndex: 'name' },
            { title: '大小', dataIndex: 'size', width: 100, render: (v: number) => formatBytes(v) },
            {
              title: '',
              key: 'op',
              width: 150,
              render: (_, row) => (
                <Space size={4}>
                  <Button
                    size="small"
                    icon={<DownloadOutlined />}
                    onClick={() => void dbApi.download(instance.containerId, row.name)}
                  >
                    下载
                  </Button>
                  <Popconfirm
                    title={`从 ${row.name} 恢复？`}
                    description="当前数据将被该备份覆盖且不可恢复；Redis 会重启容器加载 RDB"
                    onConfirm={() => void restoreBackup(row.name)}
                  >
                    <Button danger size="small" icon={<RollbackOutlined />} loading={busy}>
                      恢复
                    </Button>
                  </Popconfirm>
                </Space>
              ),
            },
          ]}
          locale={{ emptyText: <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无备份" /> }}
        />
      </Card>

      <Modal
        title={`修改账号 ${editAcct?.name ?? ''}`}
        open={!!editAcct}
        onCancel={() => setEditAcct(null)}
        onOk={() => void saveEdit()}
        confirmLoading={editSaving}
        destroyOnHidden
      >
        <Space direction="vertical" size={12} style={{ width: '100%' }}>
          <div>
            <Typography.Text type="secondary">新密码</Typography.Text>
            <Input.Password
              style={{ marginTop: 4 }}
              value={editPwd}
              onChange={(e) => setEditPwd(e.target.value)}
              placeholder="必填"
            />
          </div>
          {instance.engine === 'mysql' && (
            <div>
              <Typography.Text type="secondary">授权库（勾选即授予全部权限）</Typography.Text>
              <Checkbox.Group
                style={{ display: 'flex', flexDirection: 'column', gap: 4, marginTop: 4 }}
                value={editGrants}
                onChange={(v) => setEditGrants(v as string[])}
                options={dbs
                  .filter((d) => !d.system)
                  .map((d) => ({ value: d.name, label: d.name }))}
              />
            </div>
          )}
        </Space>
      </Modal>
    </Drawer>
  );
}

export default function DatabasePage({ engine }: { engine?: string }) {
  const [instances, setInstances] = useState<DbInstance[]>([]);
  const [loading, setLoading] = useState(false);
  const [manage, setManage] = useState<DbInstance | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setInstances(await dbApi.instances());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    const t = setInterval(() => void load(), 10000);
    return () => clearInterval(t);
  }, [load]);

  const shown = engine ? instances.filter((i) => i.engine === engine) : instances;
  const title = engine ? `${ENGINE_LABEL[engine] ?? engine} 管理` : '数据库';

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          {title}
        </Typography.Title>
        <Space>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            自动发现运行中的 MySQL / PostgreSQL / Redis / MongoDB 容器
          </Typography.Text>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      {shown.length === 0 && !loading ? (
        <Card>
          <Empty description={engine ? `暂无运行中的 ${ENGINE_LABEL[engine] ?? engine} 实例` : '暂无运行中的数据库实例'}>
            <Typography.Text type="secondary">
              可在「应用商店」安装 MySQL / PostgreSQL / Redis 等应用后回到本页管理
            </Typography.Text>
          </Empty>
        </Card>
      ) : (
        <Card>
          <Table
            rowKey="containerId"
            loading={loading}
            dataSource={shown}
            pagination={false}
            columns={[
              {
                title: '引擎',
                dataIndex: 'engine',
                hidden: !!engine,
                render: (v: string) => <Tag color={ENGINE_COLOR[v] ?? 'default'}>{ENGINE_LABEL[v] ?? v}</Tag>,
              },
              { title: '容器', dataIndex: 'containerName' },
              {
                title: '状态',
                dataIndex: 'status',
                render: (v: string) => (
                  <Tag color={v === 'running' ? 'green' : 'default'}>{v === 'running' ? '运行中' : v}</Tag>
                ),
              },
              { title: '版本', dataIndex: 'version' },
              {
                title: '端口',
                dataIndex: 'hostPort',
                render: (v: number | null) => (v ? String(v) : '-'),
              },
              {
                title: 'root 密码',
                dataIndex: 'rootPassword',
                render: (v: string | null) =>
                  v ? (
                    <Tooltip title="点击复制">
                      <Typography.Link
                        onClick={() => {
                          void navigator.clipboard.writeText(v);
                          message.success('密码已复制');
                        }}
                      >
                        已设置（点击复制）
                      </Typography.Link>
                    </Tooltip>
                  ) : (
                    '-'
                  ),
              },
              {
                title: '',
                key: 'op',
                width: 100,
                render: (_, row) => (
                  <Button type="primary" size="small" onClick={() => setManage(row)}>
                    管理
                  </Button>
                ),
              },
            ]}
          />
        </Card>
      )}

      {manage && <ManageDrawer instance={manage} onClose={() => setManage(null)} />}
    </div>
  );
}
