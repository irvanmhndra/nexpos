import { useQuery, useMutation } from '@tanstack/react-query';
import { dailySettlementService } from '@/services/dailySettlementService';
import type {
  CreateDailySettlementRequest,
  UpdateSettlementItemRequest,
  BulkUpdateSettlementItemsRequest,
  FinalizeDailySettlementRequest,
} from '@/types/dailySettlement';

interface ListParams {
  page?: number;
  per_page?: number;
  status?: string;
  branch_id?: number;
  date_from?: string;
  date_to?: string;
}

export function useDailySettlements(params: ListParams = {}) {
  return useQuery({
    queryKey: ['daily-settlements', params],
    queryFn: () => dailySettlementService.list(params),
  });
}

export function useDailySettlement(id: number) {
  return useQuery({
    queryKey: ['daily-settlements', id],
    queryFn: () => dailySettlementService.get(id),
    enabled: !!id,
  });
}

export function useDailySettlementReport(branchId: number | undefined, date: string | undefined) {
  return useQuery({
    queryKey: ['daily-settlements', 'report', branchId, date],
    queryFn: () => dailySettlementService.report(branchId!, date!),
    enabled: !!branchId && !!date,
  });
}

export function useCreateDailySettlement() {
  return useMutation({
    mutationFn: (request: CreateDailySettlementRequest) => dailySettlementService.create(request),
  });
}

export function useUpdateSettlementItem(settlementId: number) {
  return useMutation({
    mutationFn: ({ itemId, request }: { itemId: number; request: UpdateSettlementItemRequest }) =>
      dailySettlementService.updateItem(settlementId, itemId, request),
  });
}

export function useBulkUpdateSettlementItems(settlementId: number) {
  return useMutation({
    mutationFn: (request: BulkUpdateSettlementItemsRequest) =>
      dailySettlementService.bulkUpdateItems(settlementId, request),
  });
}

export function useFinalizeDailySettlement(settlementId: number) {
  return useMutation({
    mutationFn: (request: FinalizeDailySettlementRequest = {}) =>
      dailySettlementService.finalize(settlementId, request),
  });
}
