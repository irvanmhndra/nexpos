import axios from 'axios';
import { API_BASE_URL } from '@/utils/constants';

/**
 * The platform panel's API client. Staff tokens are kept apart from the tenant
 * session (different storage key, different routes): a staff member can be
 * signed in to both without one replacing the other.
 */
export const PLATFORM_TOKEN_KEY = 'nexpos_platform_token';
export const PLATFORM_USER_KEY = 'nexpos_platform_user';

export const PLATFORM_API_URL = API_BASE_URL.replace(/\/api\/v1\/?$/, '/api/platform/v1');

export const platformApi = axios.create({
  baseURL: PLATFORM_API_URL,
  timeout: 30000,
  headers: { 'Content-Type': 'application/json' },
});

platformApi.interceptors.request.use(config => {
  const token = localStorage.getItem(PLATFORM_TOKEN_KEY);
  if (token) {
    config.headers.Authorization = `Bearer ${token}`;
  }
  return config;
});

platformApi.interceptors.response.use(
  response => response,
  error => {
    if (error.response?.status === 401 && !error.config?.url?.endsWith('/auth/login')) {
      clearPlatformSession();
      window.location.replace('/platform/login');
    }
    return Promise.reject(error);
  }
);

export function clearPlatformSession() {
  localStorage.removeItem(PLATFORM_TOKEN_KEY);
  localStorage.removeItem(PLATFORM_USER_KEY);
}

// ============== Types (mirror backend/crates/http/src/platform.rs) ==============

export type StaffRole = 'admin' | 'ops' | 'support';

export interface Staff {
  id: number;
  email: string;
  name: string;
  role: StaffRole;
  all_companies: boolean;
  company_ids: number[];
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface PlatformCompany {
  id: number;
  code: string;
  name: string;
  is_active: boolean;
  created_at: string;
  users: number;
  branches: number;
  orders_30d: number;
  revenue_30d: number;
  last_order_at: string | null;
}

export interface AuditLog {
  id: number;
  platform_user_id: number;
  actor_email: string;
  action: string;
  company_id: number | null;
  target_type: string;
  target_id: number | null;
  reason: string;
  before: unknown;
  after: unknown;
  ip_address: string | null;
  created_at: string;
}

export interface Paged<T> {
  data: T[];
  total: number;
  totalPages: number;
}

interface Envelope<T> {
  success: boolean;
  message: string;
  data: T;
  meta?: { pagination?: { total_records: number; total_pages: number } };
}

async function paged<T>(path: string, params: Record<string, unknown>): Promise<Paged<T>> {
  const { data } = await platformApi.get<Envelope<T[]>>(path, { params });
  return {
    data: data.data ?? [],
    total: data.meta?.pagination?.total_records ?? 0,
    totalPages: data.meta?.pagination?.total_pages ?? 0,
  };
}

// ============== Calls ==============

export async function login(email: string, password: string) {
  const { data } = await platformApi.post<Envelope<{ access_token: string; user: Staff }>>(
    '/auth/login',
    { email, password }
  );
  localStorage.setItem(PLATFORM_TOKEN_KEY, data.data.access_token);
  localStorage.setItem(PLATFORM_USER_KEY, JSON.stringify(data.data.user));
  return data.data.user;
}

export async function logout() {
  try {
    await platformApi.post('/auth/logout');
  } finally {
    clearPlatformSession();
  }
}

export async function me() {
  const { data } = await platformApi.get<Envelope<Staff>>('/auth/me');
  localStorage.setItem(PLATFORM_USER_KEY, JSON.stringify(data.data));
  return data.data;
}

export function listCompanies(params: { search?: string; status?: string; page?: number }) {
  return paged<PlatformCompany>('/companies', { ...params, per_page: 20 });
}

export async function getCompany(id: number) {
  const { data } = await platformApi.get<Envelope<PlatformCompany>>(`/companies/${id}`);
  return data.data;
}

export async function setCompanyActive(id: number, active: boolean, reason: string) {
  const { data } = await platformApi.post<Envelope<PlatformCompany>>(
    `/companies/${id}/${active ? 'activate' : 'suspend'}`,
    { reason }
  );
  return data.data;
}

export interface SupportSession {
  access_token: string;
  expires_in: number;
  read_only: boolean;
  user: {
    id: number;
    name: string;
    email: string;
    role: string;
    company: { id: number; code: string; name: string };
    default_branch?: { id: number; code: string; name: string };
  };
}

export async function openSupportSession(id: number, reason: string) {
  const { data } = await platformApi.post<Envelope<SupportSession>>(
    `/companies/${id}/support-session`,
    { reason }
  );
  return data.data;
}

export function listAudit(params: { company_id?: number; action?: string; page?: number }) {
  return paged<AuditLog>('/audit-logs', { ...params, per_page: 30 });
}

export async function listStaff() {
  const { data } = await platformApi.get<Envelope<Staff[]>>('/staff');
  return data.data ?? [];
}

export interface StaffInput {
  email?: string;
  name?: string;
  password?: string;
  role?: StaffRole;
  all_companies?: boolean;
  company_ids?: number[];
  is_active?: boolean;
  reason: string;
}

export async function createStaff(input: StaffInput) {
  const { data } = await platformApi.post<Envelope<Staff>>('/staff', input);
  return data.data;
}

export async function updateStaff(id: number, input: StaffInput) {
  const { data } = await platformApi.put<Envelope<Staff>>(`/staff/${id}`, input);
  return data.data;
}
