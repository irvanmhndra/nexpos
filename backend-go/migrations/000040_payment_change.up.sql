-- `amount` was what the customer handed over; the shop keeps that less the change.
-- Shifts, settlements and reports add up `amount`, so the change moves out of it.
ALTER TABLE payments ADD COLUMN change_amount DECIMAL(15, 2) NOT NULL DEFAULT 0;

UPDATE payments p
SET amount = p.amount - over.change, change_amount = over.change
FROM (
    SELECT MAX(pay.id) FILTER (WHERE pay.method = 'cash') AS payment_id,
           SUM(pay.amount) - o.grand_total AS change
    FROM payments pay JOIN orders o ON o.id = pay.order_id
    WHERE pay.status != 'failed'
    GROUP BY o.id
    HAVING SUM(pay.amount) > o.grand_total
) over
WHERE p.id = over.payment_id AND p.amount - over.change >= p.refunded_amount;
