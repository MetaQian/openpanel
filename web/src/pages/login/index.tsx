import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Button, Card, Form, Input, Spin, message } from 'antd';
import { LockOutlined, UserOutlined } from '@ant-design/icons';
import { authApi } from '../../api/auth';
import { useAuthStore } from '../../stores/auth';

interface LoginFormValues {
  username: string;
  password: string;
  nickname?: string;
  confirm?: string;
}

export default function LoginPage() {
  const navigate = useNavigate();
  const token = useAuthStore((s) => s.token);
  const needSetup = useAuthStore((s) => s.needSetup);
  const setNeedSetup = useAuthStore((s) => s.setNeedSetup);
  const login = useAuthStore((s) => s.login);
  const setup = useAuthStore((s) => s.setup);

  const [loading, setLoading] = useState(false);
  const [checking, setChecking] = useState(true);
  const [form] = Form.useForm<LoginFormValues>();

  useEffect(() => {
    if (token) {
      navigate('/', { replace: true });
    }
  }, [token, navigate]);

  useEffect(() => {
    authApi
      .status()
      .then((s) => setNeedSetup(s.needSetup))
      .catch(() => setNeedSetup(false))
      .finally(() => setChecking(false));
  }, [setNeedSetup]);

  const onFinish = async (values: LoginFormValues) => {
    setLoading(true);
    try {
      if (needSetup) {
        await setup(values.username, values.password, values.nickname);
        message.success('初始化完成，欢迎使用 OpenPanel');
      } else {
        await login(values.username, values.password);
        message.success('登录成功');
      }
      navigate('/', { replace: true });
    } catch {
      // 错误提示已在 API 客户端统一处理
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="login-page">
      <Card className="login-card" bordered={false}>
        <div className="login-logo">OpenPanel</div>
        <div className="login-subtitle">
          {checking ? '正在检测面板状态...' : needSetup ? '首次使用，请创建管理员账号' : '开源服务器管理面板'}
        </div>
        {checking || needSetup === null ? (
          <div style={{ textAlign: 'center', padding: '24px 0' }}>
            <Spin />
          </div>
        ) : (
          <Form form={form} layout="vertical" onFinish={onFinish} requiredMark={false}>
            <Form.Item
              name="username"
              rules={[
                { required: true, message: '请输入用户名' },
                { pattern: /^[a-zA-Z0-9_-]{3,32}$/, message: '3-32 位字母、数字、下划线或连字符' },
              ]}
            >
              <Input prefix={<UserOutlined />} placeholder="用户名" autoComplete="username" size="large" />
            </Form.Item>
            {needSetup && (
              <Form.Item name="nickname">
                <Input placeholder="昵称（可选）" size="large" />
              </Form.Item>
            )}
            <Form.Item
              name="password"
              rules={[
                { required: true, message: '请输入密码' },
                { min: 8, message: '密码至少 8 位' },
              ]}
            >
              <Input.Password
                prefix={<LockOutlined />}
                placeholder={needSetup ? '至少 8 位，包含字母和数字' : '密码'}
                autoComplete={needSetup ? 'new-password' : 'current-password'}
                size="large"
              />
            </Form.Item>
            {needSetup && (
              <Form.Item
                name="confirm"
                dependencies={['password']}
                rules={[
                  { required: true, message: '请再次输入密码' },
                  ({ getFieldValue }) => ({
                    validator(_, value) {
                      if (!value || getFieldValue('password') === value) {
                        return Promise.resolve();
                      }
                      return Promise.reject(new Error('两次输入的密码不一致'));
                    },
                  }),
                ]}
              >
                <Input.Password prefix={<LockOutlined />} placeholder="确认密码" autoComplete="new-password" size="large" />
              </Form.Item>
            )}
            <Form.Item style={{ marginTop: 12, marginBottom: 0 }}>
              <Button type="primary" htmlType="submit" block size="large" loading={loading}>
                {needSetup ? '初始化并登录' : '登 录'}
              </Button>
            </Form.Item>
          </Form>
        )}
      </Card>
    </div>
  );
}
