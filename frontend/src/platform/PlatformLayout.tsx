import { Navigate, NavLink, Outlet, useNavigate } from 'react-router-dom';
import { Icon } from '@/components/ui';
import { cn } from '@/utils';
import { logout, PLATFORM_TOKEN_KEY } from './api';
import { can, usePlatformUser } from './usePlatformUser';

const ROLE_LABEL = { admin: 'Admin', ops: 'Ops', support: 'Support' } as const;

export function PlatformLayout() {
  const navigate = useNavigate();
  const { data: user } = usePlatformUser();

  if (!localStorage.getItem(PLATFORM_TOKEN_KEY)) {
    return <Navigate to="/platform/login" replace />;
  }

  const links = [
    { to: '/platform', label: 'Company', icon: 'domain', end: true },
    { to: '/platform/audit', label: 'Audit log', icon: 'history' },
    ...(can(user, 'manageStaff') ? [{ to: '/platform/staff', label: 'Staf', icon: 'badge' }] : []),
  ];

  const signOut = async () => {
    await logout();
    navigate('/platform/login', { replace: true });
  };

  return (
    <div className="min-h-screen bg-background-light dark:bg-background-dark">
      <header className="border-b border-gray-200 bg-slate-900 text-white dark:border-gray-800">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-4 px-4 py-3 md:px-6">
          <div className="flex items-center gap-2 font-semibold">
            <Icon name="admin_panel_settings" size={22} />
            Nexpos Platform
          </div>
          <nav className="flex flex-1 gap-1">
            {links.map(link => (
              <NavLink
                key={link.to}
                to={link.to}
                end={link.end}
                className={({ isActive }) =>
                  cn(
                    'flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm',
                    isActive ? 'bg-white/15' : 'text-white/70 hover:bg-white/10 hover:text-white'
                  )
                }
              >
                <Icon name={link.icon} size={18} />
                {link.label}
              </NavLink>
            ))}
          </nav>
          {user && (
            <div className="flex items-center gap-3 text-sm">
              <span className="text-white/80">
                {user.name} · {ROLE_LABEL[user.role]}
                {!user.all_companies && user.role !== 'admin' && ` · ${user.company_ids.length} company`}
              </span>
              <button type="button" onClick={signOut} className="rounded-lg px-2 py-1 text-white/70 hover:bg-white/10 hover:text-white">
                Keluar
              </button>
            </div>
          )}
        </div>
      </header>
      <main className="mx-auto max-w-7xl p-4 md:p-6">
        <Outlet />
      </main>
    </div>
  );
}
