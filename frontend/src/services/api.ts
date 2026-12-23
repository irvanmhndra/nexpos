import axios, { type AxiosError, type InternalAxiosRequestConfig } from 'axios';
import { API_BASE_URL } from '@/utils/constants';

// Must match AuthContext's storage keys exactly.
const ACCESS_TOKEN = 'nexpos_access_token';
const REFRESH_TOKEN = 'nexpos_refresh_token';

export const api = axios.create({
  baseURL: API_BASE_URL,
  timeout: 30000,
  headers: {
    'Content-Type': 'application/json',
  },
});

/** The branch every request works in: the one picked in the header. */
export function workInBranch(id: number | null) {
  if (id === null) delete api.defaults.headers.common['X-Branch-Id'];
  else api.defaults.headers.common['X-Branch-Id'] = String(id);
}

/** What tells which branches there are, so it can't depend on the one picked. */
const BRANCHLESS = /^\/(branches|auth)(\/|$)/;

api.interceptors.request.use(config => {
  if (BRANCHLESS.test(config.url ?? '')) config.headers.delete('X-Branch-Id');
  const token = localStorage.getItem(ACCESS_TOKEN);
  if (token) {
    config.headers.Authorization = `Bearer ${token}`;
  }
  return config;
});

/** Calls that must never trigger a token refresh: they don't use the session. */
const PUBLIC_AUTH = /\/auth\/(login|register|refresh|logout|forgot-password|reset-password)$/;

// One refresh at a time: a page that fires five requests with an expired token
// exchanges the refresh token once (it is single-use), and all five retry.
let refreshing: Promise<string | null> | null = null;

async function refreshAccessToken(): Promise<string | null> {
  const refreshToken = localStorage.getItem(REFRESH_TOKEN);
  if (!refreshToken) return null;
  try {
    // Plain axios: this request must not go through the interceptors below.
    const { data } = await axios.post(`${API_BASE_URL}/auth/refresh`, {
      refresh_token: refreshToken,
    });
    localStorage.setItem(ACCESS_TOKEN, data.data.access_token);
    localStorage.setItem(REFRESH_TOKEN, data.data.refresh_token);
    return data.data.access_token as string;
  } catch {
    return null;
  }
}

function signOut(suspended: boolean) {
  localStorage.removeItem('nexpos_user');
  localStorage.removeItem(ACCESS_TOKEN);
  localStorage.removeItem(REFRESH_TOKEN);
  localStorage.removeItem('nexpos_support_session');
  window.location.replace(suspended ? '/login?suspended=1' : '/login');
}

type RetriableConfig = InternalAxiosRequestConfig & { _retried?: boolean };

api.interceptors.response.use(
  response => response,
  async (error: AxiosError<{ error_code?: string }>) => {
    const original = error.config as RetriableConfig | undefined;
    const status = error.response?.status;
    const suspended = error.response?.data?.error_code === 'COMPANY_SUSPENDED';

    if (status === 401 && original && !original._retried && !PUBLIC_AUTH.test(original.url ?? '')) {
      original._retried = true;
      // Another tab may have refreshed already: then its new token is in storage.
      const sentWith = String(original.headers.Authorization ?? '').replace('Bearer ', '');
      const stored = localStorage.getItem(ACCESS_TOKEN);
      const token =
        stored && stored !== sentWith
          ? stored
          : await (refreshing ??= refreshAccessToken().finally(() => {
              refreshing = null;
            }));
      if (token) {
        original.headers.Authorization = `Bearer ${token}`;
        return api(original);
      }
    }

    if ((status === 401 && !PUBLIC_AUTH.test(original?.url ?? '')) || suspended) {
      signOut(suspended);
    }
    return Promise.reject(error);
  }
);
