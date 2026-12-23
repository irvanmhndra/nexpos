import { useQuery, useMutation } from '@tanstack/react-query';
import { stockOpnameService } from '@/services/stockOpnameService';
import type {
  CreateStockOpnameRequest,
  UpdateOpnameItemRequest,
  BulkUpdateOpnameItemsRequest,
  CompleteStockOpnameRequest,
} from '@/types/stockOpname';

interface ListParams {
  page?: number;
  per_page?: number;
  status?: string;
  branch_id?: number;
}

export function useStockOpnames(params: ListParams = {}) {
  return useQuery({
    queryKey: ['stock-opnames', params],
    queryFn: () => stockOpnameService.list(params),
  });
}

export function useStockOpname(id: number) {
  return useQuery({
    queryKey: ['stock-opnames', id],
    queryFn: () => stockOpnameService.get(id),
    enabled: !!id,
  });
}

export function useCreateStockOpname() {
  return useMutation({
    mutationFn: (request: CreateStockOpnameRequest) => stockOpnameService.create(request),
  });
}

export function useUpdateOpnameItem(opnameId: number) {
  return useMutation({
    mutationFn: ({ itemId, request }: { itemId: number; request: UpdateOpnameItemRequest }) =>
      stockOpnameService.updateItem(opnameId, itemId, request),
  });
}

export function useBulkUpdateOpnameItems(opnameId: number) {
  return useMutation({
    mutationFn: (request: BulkUpdateOpnameItemsRequest) =>
      stockOpnameService.bulkUpdateItems(opnameId, request),
  });
}

export function useCompleteStockOpname(opnameId: number) {
  return useMutation({
    mutationFn: (request: CompleteStockOpnameRequest = {}) =>
      stockOpnameService.complete(opnameId, request),
  });
}

export function useCancelStockOpname(opnameId: number) {
  return useMutation({
    mutationFn: () => stockOpnameService.cancel(opnameId),
  });
}
