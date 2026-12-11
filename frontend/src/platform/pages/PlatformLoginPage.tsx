import { useState } from 'react';
import { Navigate, useNavigate } from 'react-router-dom';
import { Button, Card, Icon, Input } from '@/components/ui';
import { getApiErrorMessage } from '@/utils';
import { login, PLATFORM_TOKEN_KEY } from '../api';

export function PlatformLoginPage() {
  const navigate = useNavigate();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);

  if (localStorage.getItem(PLATFORM_TOKEN_KEY)) {
    return <Navigate to="/platform" replace />;
  }

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      await login(email, password);
      navigate('/platform', { replace: true });
    } catch (err) {
      setError(getApiErrorMessage(err, 'Login gagal'));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center bg-slate-900 p-4">
      <Card className="w-full max-w-sm" padding="lg">
        <div className="mb-6 flex items-center gap-2 text-lg font-semibold text-text-main dark:text-white">
          <Icon name="admin_panel_settings" size={24} />
          Nexpos Platform
        </div>
        <p className="mb-6 text-sm text-text-sub dark:text-gray-400">Khusus tim internal. Semua aksi tercatat.</p>
        <form onSubmit={submit} className="space-y-4">
          <Input label="Email" type="email" autoComplete="username" value={email} onChange={e => setEmail(e.target.value)} required />
          <Input label="Kata sandi" type="password" autoComplete="current-password" value={password} onChange={e => setPassword(e.target.value)} required />
          {error && <p className="text-sm text-red-600" role="alert">{error}</p>}
          <Button type="submit" className="w-full" isLoading={loading}>Masuk</Button>
        </form>
      </Card>
    </div>
  );
}
