import { useCallback, useEffect, useState } from 'react';
import { Alert, Button, Card, Modal, Popconfirm, Space, Tag, Typography, message } from 'antd';
import { CloudDownloadOutlined } from '@ant-design/icons';
import { guideApi } from '../api/guide';
import type { GuideInfo, TaskState } from '../api/types';

interface Props {
  module: 'docker' | 'firewall' | 'nginx';
  onDone: () => void;
}

/** 依赖缺失时的安装引导：展示检测到的包管理器对应的安装命令，支持一键安装 */
export default function InstallGuide({ module, onDone }: Props) {
  const [guide, setGuide] = useState<GuideInfo | null>(null);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [task, setTask] = useState<TaskState | null>(null);
  const title =
    module === 'docker' ? 'Docker' : module === 'firewall' ? '防火墙' : 'Nginx';

  const load = useCallback(() => {
    guideApi
      .info(module)
      .then(setGuide)
      .catch(() => {});
  }, [module]);

  useEffect(() => {
    void load();
  }, [load]);

  // 轮询安装任务进度
  useEffect(() => {
    if (!taskId) return;
    const timer = setInterval(async () => {
      try {
        const t = await guideApi.task(taskId);
        setTask(t);
        if (t.status !== 'running') {
          clearInterval(timer);
          if (t.status === 'success') {
            message.success(`${title} 安装完成`);
            setTaskId(null);
            setTask(null);
            onDone();
          }
        }
      } catch {
        clearInterval(timer);
      }
    }, 1500);
    return () => clearInterval(timer);
  }, [taskId, onDone, title]);

  const handleInstall = async () => {
    try {
      const res = await guideApi.install(module);
      setTaskId(res.taskId);
      setTask(null);
    } catch {
      // 已提示
    }
  };

  const running = !!taskId && task?.status === 'running';

  return (
    <Card title={`${title} 未检测到`}>
      <Space direction="vertical" size={12} style={{ width: '100%' }}>
        <Alert
          type="warning"
          showIcon
          message={`当前系统未检测到 ${title} 服务`}
          description={
            guide
              ? `检测到包管理器：${guide.packageManager ?? '未知'}。可一键安装，或手动执行下列命令。`
              : '正在检测包管理器...'
          }
        />
        {guide?.commands.length ? (
          <div>
            {guide.commands.map((cmd) => (
              <Typography.Paragraph
                key={cmd}
                copyable={{ text: cmd, tooltips: ['复制', '已复制'] }}
                style={{ marginBottom: 4, fontFamily: 'ui-monospace, Menlo, monospace', fontSize: 13 }}
              >
                {cmd}
              </Typography.Paragraph>
            ))}
          </div>
        ) : (
          <Typography.Text type="secondary">
            未识别到受支持的包管理器，请参考发行版文档手动安装 {title}。
          </Typography.Text>
        )}
        {guide?.note && <Typography.Text type="secondary">{guide.note}</Typography.Text>}
        <Space>
          <Popconfirm
            title="将在本机执行上述安装命令，确定继续？"
            onConfirm={() => void handleInstall()}
            okText="安装"
            cancelText="取消"
            disabled={running}
          >
            <Button type="primary" icon={<CloudDownloadOutlined />} loading={running} disabled={running}>
              一键安装
            </Button>
          </Popconfirm>
          <Button onClick={load} disabled={running}>
            重新检测
          </Button>
        </Space>
      </Space>

      <Modal
        open={!!taskId}
        title={`${title} 安装进度`}
        footer={null}
        width={760}
        onCancel={() => setTaskId(null)}
      >
        <Space style={{ marginBottom: 8 }}>
          <Tag color={task?.status === 'success' ? 'green' : task?.status === 'failed' ? 'red' : 'processing'}>
            {task?.status === 'success' ? '成功' : task?.status === 'failed' ? '失败' : '执行中'}
          </Tag>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            安装完成后将自动刷新页面
          </Typography.Text>
        </Space>
        <pre
          style={{
            maxHeight: 360,
            overflow: 'auto',
            background: '#fafafa',
            padding: 12,
            fontSize: 12,
            margin: 0,
          }}
        >
          {(task?.lines ?? []).join('\n') || '准备中...'}
        </pre>
      </Modal>
    </Card>
  );
}
