import { useEffect, useRef, useState } from 'react';
import { Button, Modal, Space, Tag, message } from 'antd';
import { guideApi } from '../api/guide';
import type { TaskState } from '../api/types';

interface Props {
  taskId: string | null;
  title: string;
  onClose: () => void;
  onDone: () => void;
}

/** 通用异步任务进度弹窗（轮询 /tasks/{id}） */
export default function TaskModal({ taskId, title, onClose, onDone }: Props) {
  const [task, setTask] = useState<TaskState | null>(null);
  const preRef = useRef<HTMLPreElement>(null);
  // onDone 多为父组件内联函数，每次渲染都变；放 ref 里避免触发 effect 重跑造成重复提示
  const onDoneRef = useRef(onDone);
  useEffect(() => {
    onDoneRef.current = onDone;
  }, [onDone]);
  const notifiedRef = useRef<string | null>(null);

  useEffect(() => {
    setTask(null);
    if (!taskId) {
      notifiedRef.current = null;
      return;
    }
    const timer = setInterval(async () => {
      try {
        const t = await guideApi.task(taskId);
        setTask(t);
        if (t.status !== 'running') {
          clearInterval(timer);
          if (t.status === 'success' && notifiedRef.current !== taskId) {
            notifiedRef.current = taskId;
            message.success(`${title} 完成`);
            onDoneRef.current();
          }
        }
      } catch {
        clearInterval(timer);
      }
    }, 1500);
    return () => clearInterval(timer);
  }, [taskId, title]);

  // 日志自动滚动到底部
  useEffect(() => {
    if (preRef.current) preRef.current.scrollTop = preRef.current.scrollHeight;
  }, [task?.lines.length]);

  return (
    <Modal open={!!taskId} title={`${title}进度`} footer={null} width={760} onCancel={onClose}>
      <Space style={{ marginBottom: 8 }}>
        <Tag
          color={
            task?.status === 'success' ? 'green' : task?.status === 'failed' ? 'red' : 'processing'
          }
        >
          {task?.status === 'success' ? '成功' : task?.status === 'failed' ? '失败' : '执行中'}
        </Tag>
      </Space>
      <pre
        ref={preRef}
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
      <div style={{ textAlign: 'right', marginTop: 12 }}>
        <Button onClick={onClose}>关闭</Button>
      </div>
    </Modal>
  );
}
