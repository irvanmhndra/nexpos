import { useQuery, useMutation } from '@tanstack/react-query';
import { branchesService } from '@/services/branchesService';
import type { CreateBranchRequest, UpdateBranchRequest } from '@/types/branch';

interface UseBranchesParams {
  page?: number;
  per_page?: number;
  search?: string;
  is_active?: boolean;
}

export function useBranches(params: UseBranchesParams = {}) {
  return useQuery({
    queryKey: ['branches', params],
    queryFn: () => branchesService.getBranches(params),
  });
}

export function useCreateBranch() {
  return useMutation({
    mutationFn: (branch: CreateBranchRequest) => branchesService.createBranch(branch),
  });
}

export function useUpdateBranch() {
  return useMutation({
    mutationFn: ({ id, branch }: { id: number; branch: UpdateBranchRequest }) =>
      branchesService.updateBranch(id, branch),
  });
}

export function useDeleteBranch() {
  return useMutation({
    mutationFn: (id: number) => branchesService.deleteBranch(id),
  });
}
