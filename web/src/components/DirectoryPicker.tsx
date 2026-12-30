import { useCallback, useEffect, useState } from 'react';
import { Button, Input, List, Modal, Space, Typography, message } from 'antd';
import {
  ArrowUpOutlined,
  FolderAddOutlined,
  FolderOutlined,
  FolderOpenOutlined,
} from '@ant-design/icons';
import { filesApi } from '../api/files';
import type { FileEntry } from '../api/types';

interface Props {
  open: boolean;
  title?: string;
  initialPath?: string;
  onCancel: () => void;
  onSelect: (path: string) => void;
}

/** 服务器目录选择器：浏览宿主文件系统目录并确认选择 */
export default function DirectoryPicker({
  open,
  title = '选择目录',
  initialPath,
  onCancel,
  onSelect,
}: Props) {
  const [path, setPath] = useState('/');
  const [draft, setDraft] = useState('/');
  const [items, setItems] = useState<FileEntry[]>([]);
  const [parent, setParent] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [newDir, setNewDir] = useState('');
  const [creating, setCreating] = useState(false);

  const load = useCallback(async (p: string) => {
    setLoading(true);
    try {
      const res = await filesApi.list({ path: p, page: 1, pageSize: 500 });
      setPath(res.path);
      setDraft(res.path);
      setItems(res.items);
      setParent(res.parentPath);
    } catch {
      message.error('目录读取失败');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (open) void load(initialPath && initialPath.startsWith('/') ? initialPath : '/');
  }, [open, initialPath, load]);

  const goUp = () => {
    if (parent) void load(parent);
  };

  const joinPath = (dir: string, name: string) =>
    dir === '/' ? `/${name}` : `${dir}/${name}`;

  const createDir = async () => {
    const name = newDir.trim();
    if (!name) {
      message.warning('请输入目录名');
      return;
    }
    if (name.includes('/')) {
      message.warning('目录名不能包含 /，多级目录请逐级创建');
      return;
    }
    setCreating(true);
    try {
      await filesApi.mkdir(joinPath(path, name));
      message.success(`已创建 ${name}`);
      setNewDir('');
      await load(path);
    } catch {
      // 已提示
    } finally {
      setCreating(false);
    }
  };

  return (
    <Modal
      open={open}
      title={title}
      width={640}
      onCancel={onCancel}
      footer={
        <Space style={{ width: '100%', justifyContent: 'space-between' }}>
          <Typography.Text code style={{ maxWidth: 380 }} ellipsis>
            {path}
          </Typography.Text>
          <Space>
            <Button onClick={onCancel}>取消</Button>
            <Button type="primary" onClick={() => onSelect(path)}>
              选择当前目录
            </Button>
          </Space>
        </Space>
      }
    >
      <Space.Compact style={{ width: '100%', marginBottom: 12 }}>
        <Button icon={<ArrowUpOutlined />} onClick={goUp} disabled={!parent} />
        <Input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onPressEnter={() => void load(draft.trim() || '/')}
          placeholder="/opt/openpanel-data/apps"
        />
        <Button onClick={() => void load(draft.trim() || '/')}>跳转</Button>
      </Space.Compact>
      <Space.Compact style={{ width: '100%', marginBottom: 12 }}>
        <Input
          value={newDir}
          onChange={(e) => setNewDir(e.target.value)}
          onPressEnter={() => void createDir()}
          placeholder="新目录名，在当前目录下创建"
        />
        <Button
          icon={<FolderAddOutlined />}
          loading={creating}
          onClick={() => void createDir()}
        >
          新建目录
        </Button>
      </Space.Compact>
      <List
        loading={loading}
        bordered
        size="small"
        style={{ maxHeight: 380, overflow: 'auto' }}
        dataSource={items}
        renderItem={(item) => (
          <List.Item
            style={{
              cursor: item.isDir ? 'pointer' : 'default',
              opacity: item.isDir ? 1 : 0.55,
              padding: '6px 12px',
            }}
            onClick={() => item.isDir && void load(item.path)}
          >
            <Space>
              {item.isDir ? <FolderOutlined /> : <FolderOpenOutlined style={{ color: '#999' }} />}
              <span>{item.name}</span>
            </Space>
          </List.Item>
        )}
        locale={{ emptyText: '空目录' }}
      />
    </Modal>
  );
}
