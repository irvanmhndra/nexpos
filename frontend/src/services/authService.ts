import { api } from './api';

/** Password recovery and change. Sign-in itself lives in AuthContext. */
export const authService = {
  /** Always succeeds for a valid address, registered or not. */
  forgotPassword: async (email: string) => {
    await api.post('/auth/forgot-password', { email });
  },

  resetPassword: async (token: string, password: string) => {
    await api.post('/auth/reset-password', { token, password });
  },

  /** Other devices are signed out; this one stays signed in. */
  changePassword: async (currentPassword: string, newPassword: string) => {
    await api.post('/auth/change-password', {
      current_password: currentPassword,
      new_password: newPassword,
    });
  },
};
