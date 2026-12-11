import type { SupportSession } from './api';

/**
 * A support session is an ordinary tenant session the web app uses as if the
 * owner had signed in; the server refuses its writes. The flag only drives the
 * banner, so staff never mistake it for their own account.
 */
export const SUPPORT_FLAG_KEY = 'nexpos_support_session';

export interface SupportFlag {
  company: string;
  expiresAt: number;
}

export function startSupportSession(session: SupportSession) {
  localStorage.setItem('nexpos_user', JSON.stringify(session.user));
  localStorage.setItem('nexpos_access_token', session.access_token);
  // A support session can't be refreshed; the key stays empty so nothing tries.
  localStorage.removeItem('nexpos_refresh_token');
  const flag: SupportFlag = {
    company: session.user.company.name,
    expiresAt: Date.now() + session.expires_in * 1000,
  };
  localStorage.setItem(SUPPORT_FLAG_KEY, JSON.stringify(flag));
  window.open('/', '_blank', 'noopener');
}

export function readSupportFlag(): SupportFlag | null {
  try {
    const raw = localStorage.getItem(SUPPORT_FLAG_KEY);
    return raw ? (JSON.parse(raw) as SupportFlag) : null;
  } catch {
    return null;
  }
}

export function endSupportSession() {
  localStorage.removeItem(SUPPORT_FLAG_KEY);
  localStorage.removeItem('nexpos_user');
  localStorage.removeItem('nexpos_access_token');
  localStorage.removeItem('nexpos_refresh_token');
}
