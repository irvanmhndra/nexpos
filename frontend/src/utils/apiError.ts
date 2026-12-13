interface ApiErrorResponse {
  message?: string;
  error_code?: string;
}

interface AxiosLikeError {
  response?: {
    data?: ApiErrorResponse;
  };
}

/** Messages for error codes a person may hit, in the app's language. */
const MESSAGES: Record<string, string> = {
  COMPANY_SUSPENDED: 'Akun bisnis ini sedang dinonaktifkan. Hubungi tim Nexpos untuk mengaktifkannya kembali.',
  READ_ONLY_SESSION: 'Ini sesi support (hanya baca), jadi perubahan tidak disimpan.',
  TOO_MANY_ATTEMPTS: 'Terlalu banyak percobaan yang gagal. Coba lagi dalam 15 menit, atau atur ulang kata sandi.',
  USER_INACTIVE: 'Akun kamu sedang dinonaktifkan. Hubungi pemilik usaha.',
  INVALID_RESET_TOKEN: 'Tautan ini tidak valid, sudah dipakai, atau sudah kedaluwarsa. Minta tautan baru.',
  INVALID_CURRENT_PASSWORD: 'Kata sandi saat ini salah.',
};

export function messageForCode(code: string | undefined, fallback: string): string {
  return (code && MESSAGES[code]) || fallback;
}

export function getApiErrorMessage(error: unknown, fallback = 'Terjadi kesalahan, coba lagi'): string {
  const data = (error as AxiosLikeError)?.response?.data;
  return messageForCode(data?.error_code, data?.message ?? fallback);
}
