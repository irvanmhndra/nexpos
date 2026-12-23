-- Whose drawer a payment went into, and whose it was given back from. Without
-- them two open shifts at one branch each counted the whole branch's cash.
ALTER TABLE payments
    ADD COLUMN shift_id BIGINT REFERENCES shifts(id) ON DELETE SET NULL,
    ADD COLUMN refund_shift_id BIGINT REFERENCES shifts(id) ON DELETE SET NULL;
CREATE INDEX idx_payments_shift_id ON payments(shift_id) WHERE shift_id IS NOT NULL;
CREATE INDEX idx_payments_refund_shift_id ON payments(refund_shift_id) WHERE refund_shift_id IS NOT NULL;

-- Shifts open right now: the drawer of the order's cashier, else the only one open
-- at the branch. Closed shifts keep the amount they were closed with.
UPDATE payments p SET shift_id = (
    SELECT s.id FROM shifts s
    WHERE s.branch_id = o.branch_id AND s.status = 'open' AND p.paid_at >= s.opened_at
      AND (s.cashier_id = o.cashier_id
           OR (SELECT COUNT(*) FROM shifts t WHERE t.branch_id = s.branch_id AND t.status = 'open') = 1)
    ORDER BY (s.cashier_id = o.cashier_id) DESC, s.opened_at DESC LIMIT 1)
FROM orders o WHERE o.id = p.order_id
  AND EXISTS (SELECT 1 FROM shifts s WHERE s.branch_id = o.branch_id AND s.status = 'open' AND p.paid_at >= s.opened_at);
UPDATE payments p SET refund_shift_id = (
    SELECT s.id FROM shifts s
    WHERE s.branch_id = o.branch_id AND s.status = 'open' AND p.refunded_at >= s.opened_at
      AND (s.cashier_id = o.cashier_id
           OR (SELECT COUNT(*) FROM shifts t WHERE t.branch_id = s.branch_id AND t.status = 'open') = 1)
    ORDER BY (s.cashier_id = o.cashier_id) DESC, s.opened_at DESC LIMIT 1)
FROM orders o WHERE o.id = p.order_id
  AND EXISTS (SELECT 1 FROM shifts s WHERE s.branch_id = o.branch_id AND s.status = 'open' AND p.refunded_at >= s.opened_at);

-- Whether a user works everywhere, or only at their user_branches. Everyone did
-- until now, whatever user_branches says, so everyone starts with true.
ALTER TABLE users ADD COLUMN all_branches BOOLEAN NOT NULL DEFAULT true;

INSERT INTO permissions (code, name, module, description)
VALUES ('orders.discount', 'Give Discounts', 'orders', 'Can take an amount off an order line');
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code = 'orders.discount'
WHERE r.company_id IS NULL AND r.code IN ('owner', 'admin');
