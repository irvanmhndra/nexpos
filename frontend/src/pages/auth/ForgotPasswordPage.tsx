import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Button, Icon, Input } from '@/components/ui';
import { authService } from '@/services/authService';
import { getApiErrorMessage } from '@/utils/apiError';

export function ForgotPasswordPage() {
  const [email, setEmail] = useState('');
  const [sent, setSent] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState('');

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setIsLoading(true);
    try {
      await authService.forgotPassword(email.trim());
      setSent(true);
    } catch (err) {
      setError(getApiErrorMessage(err, 'Gagal mengirim tautan. Periksa alamat email lalu coba lagi.'));
    } finally {
      setIsLoading(false);
    }
  };

  return (
    <div className="w-full max-w-lg">
      <div className="mb-8">
        <h1 className="text-3xl sm:text-4xl font-extrabold text-text-main dark:text-white mb-3">
          Lupa Kata Sandi
        </h1>
        <p className="text-text-sub dark:text-gray-400 text-base font-medium">
          Masukkan email akunmu. Kami kirimkan tautan untuk membuat kata sandi baru.
        </p>
      </div>

      {sent ? (
        <div className="space-y-6">
          <div className="p-4 bg-green-50 dark:bg-green-900/20 border border-green-200 dark:border-green-800 rounded-lg">
            <p className="text-sm text-green-700 dark:text-green-400">
              Kalau <strong>{email.trim()}</strong> terdaftar, tautan untuk mengatur ulang kata sandi sudah
              dikirim ke sana. Tautan berlaku 1 jam. Cek juga folder spam.
            </p>
          </div>
          <Link
            to="/login"
            className="inline-flex items-center gap-1 text-sm font-bold text-primary hover:text-blue-600"
          >
            <Icon name="arrow_back" size="sm" /> Kembali ke halaman masuk
          </Link>
        </div>
      ) : (
        <form onSubmit={handleSubmit} className="space-y-6">
          {error && (
            <div className="p-4 bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800 rounded-lg">
              <p className="text-sm text-red-600 dark:text-red-400">{error}</p>
            </div>
          )}

          <Input
            label="Email"
            type="email"
            placeholder="nama@perusahaan.com"
            value={email}
            onChange={e => setEmail(e.target.value)}
            required
            autoFocus
            fullWidth
          />

          <Button type="submit" variant="primary" size="lg" className="w-full" isLoading={isLoading}>
            {isLoading ? 'Mengirim...' : 'Kirim Tautan'}
          </Button>

          <p className="text-center text-sm text-text-sub dark:text-gray-400">
            Ingat kata sandimu?{' '}
            <Link to="/login" className="font-bold text-primary hover:text-blue-600">
              Masuk
            </Link>
          </p>
        </form>
      )}
    </div>
  );
}
