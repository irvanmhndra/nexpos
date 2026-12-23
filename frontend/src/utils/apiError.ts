import toast from 'react-hot-toast';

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
  BRANCH_NOT_ALLOWED: 'Kamu tidak ditugaskan di cabang ini. Muat ulang halaman untuk pindah ke cabangmu.',
  EMAIL_ALREADY_EXISTS: 'Email ini sudah dipakai akun lain.',
  USER_INACTIVE: 'Akun kamu sedang dinonaktifkan. Hubungi pemilik usaha.',
  INVALID_RESET_TOKEN: 'Tautan ini tidak valid, sudah dipakai, atau sudah kedaluwarsa. Minta tautan baru.',
  INVALID_CURRENT_PASSWORD: 'Kata sandi saat ini salah.',
};

/** The API writes its messages in English; these are the ones a person may meet. */
const TRANSLATIONS: Record<string, string> = {
  'Branch code already exists': 'Kode cabang ini sudah dipakai.',
  'Category code already exists': 'Kode kategori ini sudah dipakai.',
  'Customer code already exists': 'Kode pelanggan ini sudah dipakai.',
  'Promotion code already exists': 'Kode promo ini sudah dipakai.',
  'Supplier code already exists': 'Kode supplier ini sudah dipakai.',
  'Category cannot be its own parent': 'Kategori tidak bisa menjadi induk dirinya sendiri.',
  'Circular reference detected': 'Kategori induk ini berada di bawah kategori yang sedang diubah.',
  "You don't have permission to do this": 'Peranmu tidak mengizinkan ini.',
  'Only an owner can assign the owner role': 'Hanya pemilik yang bisa menjadikan orang lain pemilik.',
  'Only an owner can change an owner': 'Hanya pemilik yang bisa mengubah akun pemilik.',
  'The company needs at least one active owner': 'Usaha ini harus punya minimal satu pemilik yang aktif.',
  'This user has recorded sales or shifts. Deactivate the account instead.':
    'Pengguna ini sudah punya riwayat penjualan atau shift. Nonaktifkan saja akunnya.',
  'There is no active branch to work in': 'Kamu belum punya cabang yang aktif. Hubungi pemilik usaha.',
  'Insufficient stock': 'Stok tidak cukup.',
  'Shift is not open': 'Shift ini sudah ditutup.',
  'Settlement is not in draft status': 'Rekap ini sudah difinalisasi.',
  'Cannot edit a finalized settlement': 'Rekap yang sudah difinalisasi tidak bisa diubah.',
  'Customer is required for delivery orders': 'Pesanan antar harus punya pelanggan.',
  'Cannot add payment to this order': 'Pesanan ini tidak bisa menerima pembayaran.',
  'Payment is more than the amount due': 'Pembayaran melebihi tagihan. Kembalian hanya untuk pembayaran tunai.',
  'Only confirmed orders can be completed': 'Hanya pesanan yang sudah dikonfirmasi yang bisa diselesaikan.',
  'Order must be fully paid before completion': 'Pesanan harus lunas sebelum diselesaikan.',
  'Cannot cancel this order': 'Pesanan ini tidak bisa dibatalkan.',
  'Cannot cancel a fully paid order. Use void with refund instead.':
    'Pesanan yang sudah lunas tidak bisa dibatalkan. Gunakan void dengan refund.',
  'Cannot void this order': 'Pesanan ini tidak bisa di-void.',
  'Refund amount exceeds available amount': 'Refund melebihi jumlah yang bisa dikembalikan.',
  'Purchase order cannot be received in its current status': 'Barang untuk PO ini tidak bisa diterima lagi.',
  'No active products found to snapshot for this branch': 'Belum ada produk aktif untuk dihitung di cabang ini.',
  'Cannot edit items on a completed or cancelled opname': 'Opname ini sudah selesai atau dibatalkan.',
  'Stock opname is not in progress': 'Opname ini tidak sedang berjalan.',
  'Only in-progress opnames can be cancelled': 'Hanya opname yang sedang berjalan yang bisa dibatalkan.',
  'file too large (max 10MB)': 'Ukuran file maksimal 10 MB.',
  'only JPG, PNG, or WEBP images are allowed': 'Gambar harus JPG, PNG, atau WEBP.',
};

function translate(message: string): string {
  const sku = message.match(/^SKU already exists: (.*)$/);
  return sku ? `SKU ${sku[1]} sudah dipakai produk lain.` : (TRANSLATIONS[message] ?? message);
}

export function messageForCode(code: string | undefined, fallback: string): string {
  return (code && MESSAGES[code]) || fallback;
}

export function getApiErrorMessage(error: unknown, fallback = 'Terjadi kesalahan, coba lagi'): string {
  const data = (error as AxiosLikeError)?.response?.data;
  return messageForCode(data?.error_code, data?.message ? translate(data.message) : fallback);
}

/** One toast per message, however many handlers report the same failure. */
export function showApiError(error: unknown, fallback?: string) {
  const message = getApiErrorMessage(error, fallback);
  toast.error(message, { id: message });
}
