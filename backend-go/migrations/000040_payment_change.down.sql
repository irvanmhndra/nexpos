UPDATE payments SET amount = amount + change_amount WHERE change_amount > 0;
ALTER TABLE payments DROP COLUMN change_amount;
