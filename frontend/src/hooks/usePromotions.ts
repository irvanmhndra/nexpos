import { useQuery, useMutation } from '@tanstack/react-query';
import { promotionsService } from '@/services/promotionsService';
import type { CreatePromotionRequest, UpdatePromotionRequest } from '@/types/promotion';

interface UsePromotionsParams {
  page?: number;
  per_page?: number;
  search?: string;
  is_active?: boolean;
  type?: string;
  status?: string;
}

export function usePromotions(params: UsePromotionsParams = {}) {
  return useQuery({
    queryKey: ['promotions', params],
    queryFn: () => promotionsService.getPromotions(params),
  });
}

export function useCreatePromotion() {
  return useMutation({
    mutationFn: (promotion: CreatePromotionRequest) => promotionsService.createPromotion(promotion),
  });
}

export function useUpdatePromotion() {
  return useMutation({
    mutationFn: ({ id, promotion }: { id: number; promotion: UpdatePromotionRequest }) =>
      promotionsService.updatePromotion(id, promotion),
  });
}

export function useDeletePromotion() {
  return useMutation({
    mutationFn: (id: number) => promotionsService.deletePromotion(id),
  });
}
