import { useLocation, useNavigate } from 'react-router-dom';
import { Button, Result } from 'antd';
import { pageMeta } from '../../config/pages';

export function PlaceholderPage({ title, desc }: { title: string; desc: string }) {
  const navigate = useNavigate();
  return (
    <Result
      status="info"
      title={title}
      subTitle={`${desc}。该模块正在开发中，将在后续版本上线。`}
      extra={
        <Button type="primary" onClick={() => navigate(-1)}>
          返回
        </Button>
      }
    />
  );
}

/** 根据当前路径渲染对应占位页；未收录的路径显示 404 */
export default function ResolvedPage() {
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const meta = pageMeta[pathname];

  if (!meta) {
    return (
      <Result
        status="404"
        title="页面不存在"
        subTitle={`未找到 ${pathname} 对应的页面`}
        extra={
          <Button type="primary" onClick={() => navigate('/')}>
            回到首页
          </Button>
        }
      />
    );
  }

  return <PlaceholderPage title={meta.title} desc={meta.desc} />;
}
