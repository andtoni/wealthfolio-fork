CREATE INDEX idx_disclosure_receipts_current_state
ON disclosure_receipts(deployment_id, account_id)
WHERE operation = 'current_state_upsert';
