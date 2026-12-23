import { Outlet, Navigate, useLocation } from 'react-router-dom';
import { Icon } from '@/components/ui';
import { useAuth } from '@/contexts/AuthContext';

// Open even while signed in: the email may be read on a browser that still has a
// session, maybe someone else's.
const RECOVERY_PATHS = ['/forgot-password', '/reset-password'];

export function AuthLayout() {
  const { pathname } = useLocation();
  const { isAuthenticated, isLoading } = useAuth();

  if (isLoading) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-background-light dark:bg-background-dark">
        <div className="text-center">
          <div className="animate-spin rounded-full h-12 w-12 border-b-2 border-primary mx-auto"></div>
          <p className="mt-4 text-text-sub dark:text-gray-400">Loading...</p>
        </div>
      </div>
    );
  }

  if (isAuthenticated && !RECOVERY_PATHS.includes(pathname)) {
    return <Navigate to="/" replace />;
  }

  return (
    <div className="min-h-screen w-full flex items-start bg-background-light dark:bg-background-dark">
      {/* Left Column: Form Section — natural height, page scrolls */}
      <div className="w-full lg:w-1/2 flex flex-col min-h-screen bg-white dark:bg-card-dark relative z-10">
        <div className="my-auto px-6 py-12 sm:px-12 lg:px-20 xl:px-32">
          {/* Logo */}
          <div className="mb-10 flex items-center gap-3">
            <div className="flex items-center justify-center size-10 rounded-xl bg-primary/10 text-primary">
              <Icon name="analytics" filled size={28} />
            </div>
            <h2 className="text-text-main dark:text-white text-2xl font-bold tracking-tight">
              Nexpos
            </h2>
          </div>

          {/* Form Content (from Outlet) */}
          <Outlet />
        </div>

        {/* Footer */}
        <div className="px-6 pb-6 text-center lg:text-left lg:px-20 xl:px-32">
          <p className="text-xs text-gray-400">
            © {new Date().getFullYear()} Nexpos. All rights reserved.
          </p>
        </div>
      </div>

      {/* Right Column: Sticky visual panel — always viewport height */}
      <div className="hidden lg:flex w-1/2 sticky top-0 h-screen relative bg-primary/5 dark:bg-background-dark flex-col overflow-hidden">
        {/* Decorative Background Elements */}
        <div className="absolute top-0 right-0 w-[500px] h-[500px] bg-blue-400/20 rounded-full blur-[100px] -translate-y-1/2 translate-x-1/2"></div>
        <div className="absolute bottom-0 left-0 w-[500px] h-[500px] bg-purple-400/20 rounded-full blur-[100px] translate-y-1/2 -translate-x-1/2"></div>

        <div className="relative z-10 flex flex-col h-full items-center justify-center pt-16 px-12">
          {/* Illustration */}
          <div className="relative w-full max-w-lg aspect-square mb-12">
            <div className="w-full h-full rounded-2xl bg-gradient-to-br from-primary/20 to-purple-500/20 flex items-center justify-center border border-white/10">
              <Icon name="bar_chart" filled size={120} className="text-primary" />
            </div>
          </div>

          {/* What the app does */}
          <div className="text-center max-w-md">
            <p className="text-xl font-bold text-text-main dark:text-white leading-relaxed">
              Kasir, stok, dan laporan toko Anda di satu tempat.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
