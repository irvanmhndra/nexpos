import { useQuery } from '@tanstack/react-query';
import { me, PLATFORM_TOKEN_KEY, PLATFORM_USER_KEY, type Staff } from './api';

function stored(): Staff | undefined {
  try {
    const raw = localStorage.getItem(PLATFORM_USER_KEY);
    return raw ? (JSON.parse(raw) as Staff) : undefined;
  } catch {
    return undefined;
  }
}

/** The signed-in staff member, refreshed from the server so role changes apply. */
export function usePlatformUser() {
  const hasToken = !!localStorage.getItem(PLATFORM_TOKEN_KEY);
  return useQuery({
    queryKey: ['platform', 'me'],
    queryFn: me,
    enabled: hasToken,
    initialData: hasToken ? stored() : undefined,
    staleTime: 60_000,
  });
}

export function can(user: Staff | undefined, action: 'suspend' | 'manageStaff'): boolean {
  if (!user) return false;
  if (action === 'manageStaff') return user.role === 'admin';
  return user.role === 'admin' || user.role === 'ops';
}
