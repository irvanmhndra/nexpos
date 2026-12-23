import { createContext, useContext, useState } from 'react';
import type { ReactNode } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, workInBranch } from '@/services/api';
import { messageForCode } from '@/utils/apiError';
import type { ApiResponse } from '@/types/api';
import type { Permission } from '@/utils/permissions';

interface User {
  id: number;
  name: string;
  email: string;
  role: string;
  /** Missing in a session stored before roles were enforced, until `/auth/me` answers. */
  permissions?: string[];
  company: {
    id: number;
    code: string;
    name: string;
  };
  default_branch?: {
    id: number;
    code: string;
    name: string;
  } | null;
}

interface AuthContextType {
  user: User | null;
  isAuthenticated: boolean;
  /** Whether the user's role allows it. */
  can: (permission: Permission) => boolean;
  login: (email: string, password: string) => Promise<void>;
  register: (name: string, email: string, password: string) => Promise<void>;
  logout: () => void;
  isLoading: boolean;
}

const AuthContext = createContext<AuthContextType | undefined>(undefined);

const API_BASE_URL = import.meta.env.VITE_API_BASE_URL || 'http://localhost:8080/api/v1';

// Storage keys
const STORAGE_KEYS = {
  USER: 'nexpos_user',
  ACCESS_TOKEN: 'nexpos_access_token',
  REFRESH_TOKEN: 'nexpos_refresh_token',
};

export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();

  // The next person on this device must not see, or work in, what this one did.
  const forgetSession = () => {
    queryClient.clear();
    workInBranch(null);
  };
  const [signedIn, setUser] = useState<User | null>(() => {
    const storedUser = localStorage.getItem(STORAGE_KEYS.USER);
    const accessToken = localStorage.getItem(STORAGE_KEYS.ACCESS_TOKEN);
    return storedUser && accessToken ? (JSON.parse(storedUser) as User) : null;
  });

  // The user as they are now: their role may have changed since they signed in.
  const me = useQuery({
    queryKey: ['auth', 'me', signedIn?.id],
    queryFn: async () => (await api.get<ApiResponse<User>>('/auth/me')).data.data,
    enabled: !!signedIn,
    staleTime: 0,
    refetchOnWindowFocus: true,
  });
  const user = signedIn && (me.data ?? signedIn);
  const isLoading = !!user && !user.permissions && me.isPending;
  const can = (permission: Permission) => user?.permissions?.includes(permission) ?? false;

  const login = async (email: string, password: string) => {
    const response = await fetch(`${API_BASE_URL}/auth/login`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email, password }),
    });

    const result = await response.json();

    if (!response.ok || !result.success) {
      throw Object.assign(new Error(messageForCode(result.error_code, result.message || 'Login gagal')), {
        code: result.error_code as string | undefined,
      });
    }

    // Backend wraps response in { success, message, data, meta }
    const { user: userData, access_token, refresh_token } = result.data;

    // Store tokens and user
    localStorage.setItem(STORAGE_KEYS.USER, JSON.stringify(userData));
    localStorage.setItem(STORAGE_KEYS.ACCESS_TOKEN, access_token);
    localStorage.setItem(STORAGE_KEYS.REFRESH_TOKEN, refresh_token);

    forgetSession();
    setUser(userData);
  };

  const register = async (name: string, email: string, password: string) => {
    const response = await fetch(`${API_BASE_URL}/auth/register`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, email, password }),
    });

    const result = await response.json();

    if (!response.ok || !result.success) {
      throw Object.assign(new Error(result.message || 'Pendaftaran gagal'), {
        status: response.status,
      });
    }

    // Backend wraps response in { success, message, data, meta }
    const { user: userData, access_token, refresh_token } = result.data;

    // Store tokens and user
    localStorage.setItem(STORAGE_KEYS.USER, JSON.stringify(userData));
    localStorage.setItem(STORAGE_KEYS.ACCESS_TOKEN, access_token);
    localStorage.setItem(STORAGE_KEYS.REFRESH_TOKEN, refresh_token);

    forgetSession();
    setUser(userData);
  };

  const logout = async () => {
    const accessToken = localStorage.getItem(STORAGE_KEYS.ACCESS_TOKEN);

    // Call logout API to revoke token
    if (accessToken) {
      try {
        await fetch(`${API_BASE_URL}/auth/logout`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${accessToken}`,
          },
        });
      } catch {
        // Ignore errors, clear local state anyway
      }
    }

    // Clear local storage
    localStorage.removeItem(STORAGE_KEYS.USER);
    localStorage.removeItem(STORAGE_KEYS.ACCESS_TOKEN);
    localStorage.removeItem(STORAGE_KEYS.REFRESH_TOKEN);
    localStorage.removeItem('nexpos_support_session');
    forgetSession();
    setUser(null);
  };

  return (
    <AuthContext.Provider
      value={{
        user,
        isAuthenticated: !!user,
        can,
        login,
        register,
        logout,
        isLoading,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

// eslint-disable-next-line react-refresh/only-export-components
export function useAuth() {
  const context = useContext(AuthContext);
  if (context === undefined) {
    throw new Error('useAuth must be used within an AuthProvider');
  }
  return context;
}
