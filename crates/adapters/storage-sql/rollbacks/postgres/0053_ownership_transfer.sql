-- Undoes 0053_ownership_transfer (E18-5, D102): the offers that nobody had
-- answered are lost, and their Owner remains the Owner. The transfers that
-- were accepted stay as they are.
DROP TABLE ownership_transfer;
