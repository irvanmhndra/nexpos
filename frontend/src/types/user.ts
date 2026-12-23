// ============== Role ==============

export interface Role {
  id: number;
  code: string;
  name: string;
  is_system: boolean;
}

// ============== User ==============

export type UserStatus = 'active' | 'inactive';

export interface User {
  id: number;
  company_id: number;
  role_id: number | null;
  email: string;
  name: string;
  status: UserStatus;
  all_branches: boolean;
  /** Where they work, the first being where they start; empty when `all_branches`. */
  branch_ids: number[];
  created_at: string;
  updated_at: string;
}

// ============== Request Types ==============

export interface CreateUserRequest {
  email: string;
  password: string;
  name: string;
  role_id?: number;
  /** Empty or left out for every branch. */
  branch_ids?: number[];
}

export interface UpdateUserRequest {
  email?: string;
  name?: string;
  role_id?: number;
  /** Empty for every branch; left out to keep what it was. */
  branch_ids?: number[];
}

export interface UpdateUserStatusRequest {
  status: UserStatus;
}

export interface ListUsersParams {
  page?: number;
  limit?: number;
  search?: string;
  status?: UserStatus;
}
