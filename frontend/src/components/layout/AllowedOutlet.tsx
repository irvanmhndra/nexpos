import { Navigate, Outlet, useLocation, useNavigate } from 'react-router-dom';
import { Button, Icon } from '@/components/ui';
import { useAuth } from '@/contexts/AuthContext';
import { pagePermission } from './navigation';

/** The page, if the user's role may open it. */
export function AllowedOutlet() {
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const { can } = useAuth();
  const permission = pagePermission(pathname);

  if (!permission || can(permission)) return <Outlet />;
  // The dashboard is where signing in leads; for a cashier that is the till.
  if (pathname === '/' && can('orders.create')) return <Navigate to="/pos" replace />;
  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 p-6 py-20 text-center">
      <Icon name="lock" size={48} className="text-text-sub dark:text-gray-400" />
      <div>
        <h1 className="text-xl font-bold text-text-main dark:text-white">Kamu tidak punya akses ke halaman ini</h1>
        <p className="mt-1 text-sm text-text-sub dark:text-gray-400">
          Minta pemilik usaha mengubah peranmu kalau kamu membutuhkannya.
        </p>
      </div>
      {can('orders.create') && <Button onClick={() => navigate('/pos')}>Ke Kasir</Button>}
    </div>
  );
}
