import { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { Button, Icon, Input } from '@/components/ui';
import { useAuth } from '@/contexts/AuthContext';
import { authService } from '@/services/authService';
import { getApiErrorMessage } from '@/utils/apiError';

const MIN_LENGTH = 8;

export function ResetPasswordPage() {
  const { logout } = useAuth();
  const [searchParams] = useSearchParams();
  const token = searchParams.get('token') ?? '';
  const [password, setPassword] = useState('');
  const [confirm, setConfirm] = useState('');
  const [done, setDone] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState('');
  // The link is dead (used, expired, or made up): offer a new one.
  const [linkInvalid, setLinkInvalid] = useState(false);

  const tooShort = password.length > 0 && password.length < MIN_LENGTH;
  const mismatch = confirm.length > 0 && password !== confirm;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (password.length < MIN_LENGTH || password !== confirm) return;
    setError('');
    setIsLoading(true);
    try {
      await authService.resetPassword(token, password);
      setDone(true);
      // The server has ended the user's sessions, probably this browser's too.
      logout();
    } catch (err) {
      const code = (err as { response?: { data?: { error_code?: string } } }).response?.data?.error_code;
      setLinkInvalid(code === 'INVALID_RESET_TOKEN');
      setError(getApiErrorMessage(err, 'Gagal menyimpan kata sandi baru. Coba lagi.'));
    } finally {
      setIsLoading(false);
    }
  };

  return (
    <div className="w-full max-w-lg">
      <div className="mb-8">
        <h1 className="text-3xl sm:text-4xl font-extrabold text-text-main dark:text-white mb-3">
          Buat Kata Sandi Baru
        </h1>
        <p className="text-text-sub dark:text-gray-400 text-base font-medium">
          Setelah disimpan, kamu akan dikeluarkan dari semua perangkat.
        </p>
      </div>

      {!token ? (
        <div className="space-y-6">
          <div className="p-4 bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800 rounded-lg">
            <p className="text-sm text-red-600 dark:text-red-400">
              Tautan ini tidak lengkap. Buka lagi tautan dari email, atau minta tautan baru.
            </p>
          </div>
          <Link to="/forgot-password" className="text-sm font-bold text-primary hover:text-blue-600">
            Minta tautan baru
          </Link>
        </div>
      ) : done ? (
        <div className="space-y-6">
          <div className="p-4 bg-green-50 dark:bg-green-900/20 border border-green-200 dark:border-green-800 rounded-lg">
            <p className="text-sm text-green-700 dark:text-green-400">
              Kata sandi baru sudah disimpan. Silakan masuk dengan kata sandi baru.
            </p>
          </div>
          <Link to="/login">
            <Button variant="primary" size="lg" className="w-full" rightIcon={<Icon name="arrow_forward" size="sm" />}>
              Masuk
            </Button>
          </Link>
        </div>
      ) : (
        <form onSubmit={handleSubmit} className="space-y-6">
          {error && (
            <div className="p-4 bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800 rounded-lg">
              <p className="text-sm text-red-600 dark:text-red-400">{error}</p>
              {linkInvalid && (
                <Link
                  to="/forgot-password"
                  className="mt-2 inline-block text-sm font-bold text-primary hover:text-blue-600"
                >
                  Minta tautan baru
                </Link>
              )}
            </div>
          )}

          <Input
            label="Kata Sandi Baru"
            type="password"
            placeholder={`Minimal ${MIN_LENGTH} karakter`}
            value={password}
            onChange={e => setPassword(e.target.value)}
            error={tooShort ? `Minimal ${MIN_LENGTH} karakter` : undefined}
            autoFocus
            fullWidth
          />
          <Input
            label="Ulangi Kata Sandi Baru"
            type="password"
            placeholder="Ketik ulang kata sandi baru"
            value={confirm}
            onChange={e => setConfirm(e.target.value)}
            error={mismatch ? 'Kata sandi tidak sama' : undefined}
            fullWidth
          />

          <Button
            type="submit"
            variant="primary"
            size="lg"
            className="w-full"
            isLoading={isLoading}
            disabled={password.length < MIN_LENGTH || password !== confirm}
          >
            {isLoading ? 'Menyimpan...' : 'Simpan Kata Sandi'}
          </Button>
        </form>
      )}
    </div>
  );
}
