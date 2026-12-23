import { isRouteErrorResponse, useRouteError } from 'react-router-dom';
import { Button, Icon } from '@/components/ui';

/** Shown for an unknown address, and when a page fails to load or crashes. */
export function ErrorPage() {
  const error = useRouteError();
  const isNotFound = isRouteErrorResponse(error) && error.status === 404;

  return (
    <div className="min-h-screen flex flex-col items-center justify-center gap-4 p-6 text-center bg-background-light dark:bg-background-dark">
      <Icon name={isNotFound ? 'search_off' : 'error'} size={48} className="text-text-sub dark:text-gray-400" />
      <div>
        <h1 className="text-xl font-bold text-text-main dark:text-white">
          {isNotFound ? 'Halaman tidak ditemukan' : 'Halaman gagal dimuat'}
        </h1>
        <p className="mt-1 text-sm text-text-sub dark:text-gray-400">
          {isNotFound
            ? 'Alamat ini tidak ada atau sudah dipindah.'
            : 'Muat ulang halaman ini. Kalau masih gagal, coba lagi beberapa saat.'}
        </p>
      </div>
      <div className="flex gap-3">
        {!isNotFound && <Button onClick={() => window.location.reload()}>Muat Ulang</Button>}
        <Button variant={isNotFound ? 'primary' : 'outline'} onClick={() => window.location.assign('/')}>
          Ke Dashboard
        </Button>
      </div>
    </div>
  );
}
