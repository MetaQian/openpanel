import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import {
  Breadcrumb,
  Button,
  Drawer,
  Input,
  Modal,
  Popconfirm,
  Space,
  Spin,
  Switch,
  Table,
  Tag,
  Tooltip,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import {
  ArrowLeftOutlined,
  DeleteOutlined,
  DownloadOutlined,
  EditOutlined,
  FileAddOutlined,
  FileOutlined,
  FolderAddOutlined,
  FolderOutlined,
  FolderOpenOutlined,
  RestOutlined,
  ReloadOutlined,
  UploadOutlined,
} from '@ant-design/icons';
import dayjs from 'dayjs';
import { filesApi } from '../../api/files';
import type { FileEntry, FileListResponse, TrashEntry } from '../../api/types';
import { formatBytes } from '../../utils/format';

function dirname(path: string): string {
  const index = path.lastIndexOf('/');
  return index <= 0 ? '/' : path.slice(0, index);
}

function joinPath(dir: string, name: string): string {
  return dir === '/' ? `/${name}` : `${dir}/${name}`;
}

export default function FilesPage() {
  // 支持 ?path= 深链（如从其他页面跳转到指定目录）
  const [path, setPath] = useState(
    () => new URLSearchParams(window.location.search).get('path') || '/',
  );
  const [data, setData] = useState<FileListResponse | null>(null);
  const [keyword, setKeyword] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(50);
  const [loading, setLoading] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const [overwrite, setOverwrite] = useState(false);

  const [createKind, setCreateKind] = useState<'dir' | 'file' | null>(null);
  const [createName, setCreateName] = useState('');
  const [creating, setCreating] = useState(false);

  const [editor, setEditor] = useState<{ path: string; content: string } | null>(null);
  const [editorLoading, setEditorLoading] = useState(false);
  const [saving, setSaving] = useState(false);

  const [renameTarget, setRenameTarget] = useState<FileEntry | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [chmodTarget, setChmodTarget] = useState<FileEntry | null>(null);
  const [chmodValue, setChmodValue] = useState('');
  const uploadInputRef = useRef<HTMLInputElement>(null);
  const [trashOpen, setTrashOpen] = useState(false);
  const [trashItems, setTrashItems] = useState<TrashEntry[]>([]);
  const [trashLoading, setTrashLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await filesApi.list({
        path,
        keyword: keyword || undefined,
        page,
        pageSize,
      });
      setData(res);
      setSelected([]);
    } catch {
      // 错误提示已在客户端统一处理
    } finally {
      setLoading(false);
    }
  }, [path, keyword, page, pageSize]);

  useEffect(() => {
    void load();
  }, [load]);

  const navigateTo = (next: string) => {
    setPath(next);
    setPage(1);
    setKeyword('');
  };

  const breadcrumbItems = useMemo(() => {
    const segments = path.split('/').filter(Boolean);
    const items: { key: string; title: ReactNode }[] = [
      { key: '/', title: <a onClick={() => navigateTo('/')}>根目录</a> },
    ];
    let acc = '';
    segments.forEach((seg, index) => {
      acc += `/${seg}`;
      const isLast = index === segments.length - 1;
      items.push({
        key: acc,
        title: isLast ? seg : <a onClick={() => navigateTo(acc)}>{seg}</a>,
      });
    });
    return items;
  }, [path]);

  const handleCreate = async () => {
    const name = createName.trim();
    if (!name || !createKind) return;
    setCreating(true);
    try {
      const target = joinPath(path, name);
      if (createKind === 'dir') {
        await filesApi.mkdir(target);
      } else {
        await filesApi.write(target, '');
      }
      message.success('创建成功');
      setCreateKind(null);
      setCreateName('');
      void load();
    } catch {
      // 已提示
    } finally {
      setCreating(false);
    }
  };

  const handleRename = async () => {
    const name = renameValue.trim();
    if (!renameTarget || !name) return;
    try {
      await filesApi.rename(renameTarget.path, joinPath(dirname(renameTarget.path), name));
      message.success('重命名成功');
      setRenameTarget(null);
      void load();
    } catch {
      // 已提示
    }
  };

  const handleChmod = async () => {
    if (!chmodTarget) return;
    try {
      await filesApi.chmod(chmodTarget.path, chmodValue.trim());
      message.success('权限已更新');
      setChmodTarget(null);
      void load();
    } catch {
      // 已提示
    }
  };

  // 删除 = 移入回收站
  const handleDelete = async (paths: string[]) => {
    try {
      await filesApi.trashMove(paths);
      message.success('已移入回收站');
      void load();
    } catch {
      // 已提示
    }
  };

  const loadTrash = useCallback(async () => {
    setTrashLoading(true);
    try {
      setTrashItems(await filesApi.trashList());
    } catch {
      // 已提示
    } finally {
      setTrashLoading(false);
    }
  }, []);

  const openTrash = () => {
    setTrashOpen(true);
    void loadTrash();
  };

  const restoreTrash = async (id: string) => {
    try {
      await filesApi.trashRestore(id);
      message.success('已恢复');
      void loadTrash();
      void load();
    } catch {
      // 已提示
    }
  };

  const deleteTrash = async (id: string) => {
    try {
      await filesApi.trashDelete(id);
      message.success('已彻底删除');
      void loadTrash();
    } catch {
      // 已提示
    }
  };

  const emptyTrash = async () => {
    try {
      await filesApi.trashEmpty();
      message.success('回收站已清空');
      void loadTrash();
    } catch {
      // 已提示
    }
  };

  const compressSelected = async () => {
    try {
      const res = await filesApi.compress(selected, path);
      message.success(`已压缩为 ${res.archive.split('/').pop()}`);
      void load();
    } catch {
      // 已提示
    }
  };

  const extractEntry = async (entry: FileEntry) => {
    try {
      await filesApi.extract(entry.path, path);
      message.success('解压完成');
      void load();
    } catch {
      // 已提示
    }
  };

  const openEditor = async (entry: FileEntry) => {
    setEditor({ path: entry.path, content: '' });
    setEditorLoading(true);
    try {
      const res = await filesApi.read(entry.path);
      setEditor({ path: res.path, content: res.content });
    } catch {
      setEditor(null);
    } finally {
      setEditorLoading(false);
    }
  };

  const handleSave = async () => {
    if (!editor) return;
    setSaving(true);
    try {
      await filesApi.write(editor.path, editor.content);
      message.success('保存成功');
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const handleUpload = async (files: File[]) => {
    if (!files.length) return;
    try {
      await filesApi.upload(path, files, overwrite);
      message.success('上传完成');
      void load();
    } catch {
      // 已提示
    }
  };

  const handleDownload = async (entry: FileEntry) => {
    const hide = message.loading('正在下载...', 0);
    try {
      await filesApi.download(entry.path, entry.name);
      message.success('下载完成');
    } catch {
      message.error('下载失败');
    } finally {
      hide();
    }
  };

  const columns: TableProps<FileEntry>['columns'] = [
    {
      title: '名称',
      dataIndex: 'name',
      render: (_, row) => (
        <Space size={6}>
          {row.isDir ? (
            <FolderOutlined style={{ color: '#fa8c16' }} />
          ) : (
            <FileOutlined style={{ color: '#8c8c8c' }} />
          )}
          <a onClick={() => (row.isDir ? navigateTo(row.path) : void openEditor(row))}>
            {row.name}
          </a>
          {row.isSymlink && <Tag>链接</Tag>}
        </Space>
      ),
    },
    {
      title: '大小',
      dataIndex: 'size',
      width: 110,
      render: (_, row) => (row.isDir ? '-' : formatBytes(row.size)),
    },
    {
      title: '权限',
      dataIndex: 'modeStr',
      width: 140,
      render: (_, row) => (
        <Tooltip title="点击修改权限">
          <Tag
            color="blue"
            style={{ cursor: 'pointer', fontFamily: 'monospace' }}
            onClick={() => {
              setChmodTarget(row);
              setChmodValue(row.mode.toString(8));
            }}
          >
            {row.modeStr}
          </Tag>
        </Tooltip>
      ),
    },
    {
      title: '修改时间',
      dataIndex: 'modifiedAt',
      width: 180,
      render: (_, row) =>
        row.modifiedAt ? dayjs(row.modifiedAt).format('YYYY-MM-DD HH:mm:ss') : '-',
    },
    {
      title: '操作',
      key: 'actions',
      width: 320,
      render: (_, row) => (
        <Space size={0}>
          {!row.isDir && (
            <Button
              type="link"
              size="small"
              icon={<EditOutlined />}
              onClick={() => void openEditor(row)}
            >
              编辑
            </Button>
          )}
          {!row.isDir && isArchive(row.name) && (
            <Button type="link" size="small" onClick={() => void extractEntry(row)}>
              解压
            </Button>
          )}
          <Button
            type="link"
            size="small"
            icon={<DownloadOutlined />}
            onClick={() => void handleDownload(row)}
          >
            下载
          </Button>
          <Button
            type="link"
            size="small"
            onClick={() => {
              setRenameTarget(row);
              setRenameValue(row.name);
            }}
          >
            重命名
          </Button>
          <Popconfirm
            title={`确定删除 ${row.name}？`}
            description="删除后不可恢复，请确认。"
            onConfirm={() => void handleDelete([row.path])}
            okText="删除"
            okButtonProps={{ danger: true }}
            cancelText="取消"
          >
            <Button type="link" size="small" danger icon={<DeleteOutlined />}>
              删除
            </Button>
          </Popconfirm>
        </Space>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          文件管理
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>

      <Space direction="vertical" size={12} style={{ width: '100%' }}>
        <Space wrap>
          <Tooltip title="返回上级目录">
            <Button
              icon={<ArrowLeftOutlined />}
              disabled={!data?.parentPath}
              onClick={() => data?.parentPath && navigateTo(data.parentPath)}
            />
          </Tooltip>
          <Button
            icon={<FolderAddOutlined />}
            onClick={() => {
              setCreateKind('dir');
              setCreateName('');
            }}
          >
            新建目录
          </Button>
          <Button
            icon={<FileAddOutlined />}
            onClick={() => {
              setCreateKind('file');
              setCreateName('');
            }}
          >
            新建文件
          </Button>
          <input
            ref={uploadInputRef}
            type="file"
            multiple
            hidden
            onChange={(e) => {
              void handleUpload(Array.from(e.target.files ?? []));
              e.target.value = '';
            }}
          />
          <Button icon={<UploadOutlined />} onClick={() => uploadInputRef.current?.click()}>
            上传
          </Button>
          <Space size={4}>
            <Switch size="small" checked={overwrite} onChange={setOverwrite} />
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              覆盖同名
            </Typography.Text>
          </Space>
          {selected.length > 0 && (
            <Popconfirm
              title={`将选中的 ${selected.length} 项移入回收站？`}
              onConfirm={() => void handleDelete(selected)}
              okText="移入回收站"
              okButtonProps={{ danger: true }}
              cancelText="取消"
            >
              <Button danger icon={<DeleteOutlined />}>
                批量删除
              </Button>
            </Popconfirm>
          )}
          <Button
            icon={<FolderOpenOutlined />}
            disabled={selected.length === 0}
            onClick={() => void compressSelected()}
          >
            压缩
          </Button>
          <Button icon={<RestOutlined />} onClick={openTrash}>
            回收站
          </Button>
        </Space>

        <Space wrap style={{ width: '100%', justifyContent: 'space-between' }}>
          <Breadcrumb items={breadcrumbItems} />
          <Input.Search
            allowClear
            placeholder="按名称过滤"
            style={{ width: 240 }}
            onSearch={(value) => {
              setKeyword(value);
              setPage(1);
            }}
          />
        </Space>

        <Table<FileEntry>
          rowKey="path"
          size="middle"
          loading={loading}
          columns={columns}
          dataSource={data?.items ?? []}
          rowSelection={{
            selectedRowKeys: selected,
            onChange: (keys) => setSelected(keys as string[]),
          }}
          pagination={{
            current: page,
            pageSize,
            total: data?.total ?? 0,
            showSizeChanger: true,
            showTotal: (total) => `共 ${total} 项`,
            onChange: (nextPage, nextSize) => {
              setPage(nextPage);
              setPageSize(nextSize);
            },
          }}
        />
      </Space>

      <Modal
        title={createKind === 'dir' ? '新建目录' : '新建文件'}
        open={createKind !== null}
        onOk={() => void handleCreate()}
        confirmLoading={creating}
        onCancel={() => setCreateKind(null)}
        okText="创建"
        cancelText="取消"
        destroyOnHidden
      >
        <Typography.Paragraph type="secondary" style={{ fontSize: 12 }}>
          将在 {path} 下创建
        </Typography.Paragraph>
        <Input
          placeholder="名称"
          value={createName}
          onChange={(e) => setCreateName(e.target.value)}
          onPressEnter={() => void handleCreate()}
          autoFocus
        />
      </Modal>

      <Modal
        title={`重命名：${renameTarget?.name ?? ''}`}
        open={renameTarget !== null}
        onOk={() => void handleRename()}
        onCancel={() => setRenameTarget(null)}
        okText="重命名"
        cancelText="取消"
        destroyOnHidden
      >
        <Input
          value={renameValue}
          onChange={(e) => setRenameValue(e.target.value)}
          onPressEnter={() => void handleRename()}
          autoFocus
        />
      </Modal>

      <Modal
        title={`修改权限：${chmodTarget?.path ?? ''}`}
        open={chmodTarget !== null}
        onOk={() => void handleChmod()}
        onCancel={() => setChmodTarget(null)}
        okText="保存"
        cancelText="取消"
        destroyOnHidden
      >
        <Typography.Paragraph type="secondary" style={{ fontSize: 12 }}>
          当前：{chmodTarget?.modeStr}。输入八进制权限，如 755、644。
        </Typography.Paragraph>
        <Input
          value={chmodValue}
          onChange={(e) => setChmodValue(e.target.value)}
          onPressEnter={() => void handleChmod()}
          autoFocus
        />
      </Modal>

      <Drawer
        title={
          <Typography.Text copyable={{ text: editor?.path }}>
            {editor?.path ?? '编辑器'}
          </Typography.Text>
        }
        width="60%"
        open={editor !== null}
        onClose={() => setEditor(null)}
        destroyOnHidden
        extra={
          <Button type="primary" loading={saving} onClick={() => void handleSave()}>
            保存
          </Button>
        }
      >
        {editorLoading ? (
          <div style={{ textAlign: 'center', padding: '48px 0' }}>
            <Spin />
          </div>
        ) : editor ? (
          <Input.TextArea
            value={editor.content}
            onChange={(e) => setEditor({ ...editor, content: e.target.value })}
            autoSize={{ minRows: 20 }}
            style={{ fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace', fontSize: 13 }}
          />
        ) : null}
      </Drawer>

      <Modal
        title="回收站"
        open={trashOpen}
        footer={
          <Space>
            <Popconfirm
              title="清空回收站？所有条目将被彻底删除。"
              onConfirm={() => void emptyTrash()}
              okText="清空"
              okButtonProps={{ danger: true }}
              cancelText="取消"
            >
              <Button danger>清空回收站</Button>
            </Popconfirm>
            <Button onClick={() => setTrashOpen(false)}>关闭</Button>
          </Space>
        }
        width={760}
        onCancel={() => setTrashOpen(false)}
      >
        <Table<TrashEntry>
          rowKey="id"
          size="small"
          loading={trashLoading}
          columns={[
            { title: '名称', dataIndex: 'name', ellipsis: true },
            {
              title: '原路径',
              dataIndex: 'originalPath',
              ellipsis: true,
              render: (v: string) => <code style={{ fontSize: 12 }}>{v}</code>,
            },
            {
              title: '大小',
              dataIndex: 'size',
              width: 100,
              render: (v: number) => formatBytes(v),
            },
            {
              title: '操作',
              key: 'actions',
              width: 130,
              render: (_, row) => (
                <Space size={0}>
                  <Button type="link" size="small" onClick={() => void restoreTrash(row.id)}>
                    恢复
                  </Button>
                  <Popconfirm
                    title="彻底删除该条目？"
                    onConfirm={() => void deleteTrash(row.id)}
                    okText="删除"
                    okButtonProps={{ danger: true }}
                    cancelText="取消"
                  >
                    <Button type="link" size="small" danger>
                      彻底删除
                    </Button>
                  </Popconfirm>
                </Space>
              ),
            },
          ]}
          dataSource={trashItems}
          pagination={false}
        />
      </Modal>
    </div>
  );
}

function isArchive(name: string): boolean {
  return /\.(tar|tar\.gz|tgz|tar\.bz2|tar\.xz)$/i.test(name);
}
