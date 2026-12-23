import { useQuery, useMutation } from '@tanstack/react-query';
import { usersService } from '@/services/usersService';
import type {
  CreateUserRequest,
  UpdateUserRequest,
  UpdateUserStatusRequest,
  ListUsersParams,
} from '@/types/user';

export function useUsers(params: ListUsersParams = {}) {
  return useQuery({
    queryKey: ['users', params],
    queryFn: () => usersService.getUsers(params),
  });
}

/** The roles a user can be given. */
export function useRoles() {
  return useQuery({
    queryKey: ['roles'],
    queryFn: () => usersService.getRoles(),
  });
}

export function useUser(id: number) {
  return useQuery({
    queryKey: ['users', id],
    queryFn: () => usersService.getUser(id),
    enabled: !!id,
  });
}

export function useCreateUser() {
  return useMutation({
    mutationFn: (data: CreateUserRequest) => usersService.createUser(data),
  });
}

export function useUpdateUser() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: UpdateUserRequest }) =>
      usersService.updateUser(id, data),
  });
}

export function useUpdateUserStatus() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: UpdateUserStatusRequest }) =>
      usersService.updateUserStatus(id, data),
  });
}

export function useDeleteUser() {
  return useMutation({
    mutationFn: (id: number) => usersService.deleteUser(id),
  });
}
