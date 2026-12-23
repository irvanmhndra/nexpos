-- role_permissions rows go with their permissions (ON DELETE CASCADE).
-- The roles given to users stay.
DELETE FROM permissions WHERE code IN (
    'customers.manage', 'customers.delete', 'promotions.manage', 'purchasing.manage',
    'shifts.manage', 'settlements.manage', 'expenses.manage'
);
