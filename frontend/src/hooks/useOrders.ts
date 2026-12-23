import { useQuery, useMutation } from '@tanstack/react-query';
import { ordersService } from '@/services/ordersService';
import type {
  CreateOrderRequest,
  UpdateOrderRequest,
  AddPaymentRequest,
  CompleteOrderRequest,
  CancelOrderRequest,
  VoidOrderRequest,
  RefundPaymentRequest,
  OrderListParams,
} from '@/types/order';

interface PreviewItem {
  product_variant_id: number;
  quantity: number;
}

export function useOrderPreview(items: PreviewItem[], promoCode: string) {
  return useQuery({
    queryKey: ['order-preview', promoCode, items.map(i => `${i.product_variant_id}:${i.quantity}`).join(',')],
    queryFn: () =>
      ordersService.previewOrder({
        items: items.map(i => ({ ...i, discount_amount: 0 })),
        promo_code: promoCode,
      }),
    enabled: items.length > 0,
    staleTime: 10_000,
    retry: false,
  });
}

export function useOrders(params: OrderListParams = {}) {
  return useQuery({
    queryKey: ['orders', params],
    queryFn: () => ordersService.getOrders(params),
  });
}

export function useOrder(id: number) {
  return useQuery({
    queryKey: ['orders', id],
    queryFn: () => ordersService.getOrder(id),
    enabled: !!id,
  });
}

export function useCreateOrder() {
  return useMutation({
    mutationFn: (data: CreateOrderRequest) => ordersService.createOrder(data),
    meta: { suppressToast: true }, // error shown inline in POSPage
  });
}

export function useUpdateOrder() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: UpdateOrderRequest }) =>
      ordersService.updateOrder(id, data),
  });
}

export function useConfirmOrder() {
  return useMutation({
    mutationFn: (id: number) => ordersService.confirmOrder(id),
  });
}

export function useAddPayment() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: AddPaymentRequest }) =>
      ordersService.addPayment(id, data),
  });
}

export function useCompleteOrder() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data?: CompleteOrderRequest }) =>
      ordersService.completeOrder(id, data),
  });
}

export function useCancelOrder() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: CancelOrderRequest }) =>
      ordersService.cancelOrder(id, data),
  });
}

export function useVoidOrder() {
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: VoidOrderRequest }) =>
      ordersService.voidOrder(id, data),
  });
}

export function useRefundPayment() {
  return useMutation({
    mutationFn: ({ orderId, data }: { orderId: number; data: RefundPaymentRequest }) =>
      ordersService.refundPayment(orderId, data),
  });
}
