import { useCallback, useEffect, useState } from 'react';
import { Button, Popconfirm, Space, Tag, Typography, message } from 'antd';
import { useNavigate } from 'react-router-dom';
import { updateApi } from '../../api/update';
import type { UpdateState } from '../../api/types';

/** 更新详情页：本地状态展示分类 changelog，确认更新后联网执行 */
export default function UpdatePage() {
  const navigate = useNavigate();
  const [state, setState] = useState<UpdateState | null>(null);
  const [checking, setChecking] = useState(false);
  const [updating, setUpdating] = useState(false);

  const load = useCallback(async () => {
    try {
      setState(await updateApi.state());
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const doCheck = async () => {
    setChecking(true);
    try {
      setState(await updateApi.check());
      if (!state?.available) {
        // 重检后仍无更新给个明确反馈
      }
    } catch {
      // 已提示
    } finally {
      setChecking(false);
    }
  };

  const doUpdate = async () => {
    setUpdating(true);
    try {
      await updateApi.run();
      message.loading({ content: '更新中，面板即将重启…', key: 'update', duration: 0 });
      const current = state?.current ?? '';
      for (let i = 0; i < 60; i += 1) {
        await new Promise((r) => setTimeout(r, 2000));
        try {
          const res = await fetch('/api/v1/health');
          if (res.ok) {
            const d = await res.json();
            if (d.version && d.version !== current) {
              message.success({ content: '更新完成', key: 'update' });
              window.location.reload();
              return;
            }
          }
        } catch {
          // 重启期间忽略
        }
      }
      message.warning({ content: '面板暂未恢复，请稍后手动刷新', key: 'update' });
      setUpdating(false);
    } catch {
      // 已提示
      setUpdating(false);
    }
  };

  const sections: { key: 'added' | 'changed' | 'fixed' | 'other'; label: string; color: string }[] = [
    { key: 'added', label: '新增', color: 'green' },
    { key: 'changed', label: '修改', color: 'blue' },
    { key: 'fixed', label: '修复', color: 'orange' },
    { key: 'other', label: '其他', color: 'default' },
  ];

  return (
    <div style={{ maxWidth: 760 }}>
      <div className="page-header">
        <Space>
          <Typography.Title level={4} style={{ margin: 0 }}>
            更新详情
          </Typography.Title>
          <Button size="small" onClick={() => navigate(-1)}>
            返回
          </Button>
        </Space>
      </div>
      {state && (
        <Space wrap style={{ marginBottom: 16 }}>
          <Tag color="blue">当前 v{state.current}</Tag>
          {state.available ? (
            <Tag color="orange">新版本 v{state.latest}</Tag>
          ) : (
            <Tag color="green">已是最新</Tag>
          )}
          {state.publishedAt && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              发布于 {state.publishedAt.slice(0, 19).replace('T', ' ')}
            </Typography.Text>
          )}
          {state.checkedAt && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              上次检查 {state.checkedAt}
            </Typography.Text>
          )}
          <Button size="small" loading={checking} onClick={() => void doCheck()}>
            重新检查
          </Button>
          {state.available && (
            <Popconfirm
              title="确认更新？面板将在文件替换后自动重启。"
              onConfirm={() => void doUpdate()}
              okText="确认更新"
              cancelText="取消"
            >
              <Button size="small" type="primary" loading={updating}>
                确认更新
              </Button>
            </Popconfirm>
          )}
        </Space>
      )}
      {state &&
        sections.map(
          (s) =>
            state.changelog[s.key].length > 0 && (
              <div key={s.key} style={{ marginBottom: 12 }}>
                <Tag color={s.color}>{s.label}</Tag>
                <ul style={{ margin: '4px 0 0', paddingLeft: 20 }}>
                  {state.changelog[s.key].map((x, i) => (
                    <li key={i}>{x}</li>
                  ))}
                </ul>
              </div>
            ),
        )}
      {state && !state.available && !state.changelog.added.length && !state.changelog.changed.length && !state.changelog.fixed.length && !state.changelog.other.length && (
        <Typography.Text type="secondary">
          暂无更新内容记录。后台每 6 小时自动检查一次，有新版本时此处会展示分类 changelog。
        </Typography.Text>
      )}
    </div>
  );
}
