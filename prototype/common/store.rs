// For the round-trip check: every contract, allocation, witness and invalid operation of the RGB store, read through rgb-lib's `RgbStore` for `&DbTxn`.
use super::*;
use rgbstd::persistence::RgbStore as _;
impl Wallet {
    /// The rows of the RGB store.
    pub fn store_facts(&self) -> Result<serde_json::Value, Error> {
        let txn = self.database().begin_transaction()?;
        let s = &txn;
        let mut out = serde_json::Map::new();
        for g in s.geneses() {
            let id = g?.contract_id();
            for (name, v) in [("all", Visibility::All), ("valid", Visibility::Valid)] {
                let mut rows: Vec<String> = s.allocations(id, AllocationFilter::all(v))?.iter().map(|r| format!("{r:?}")).collect();
                rows.sort();
                out.insert(format!("{id} {name}"), rows.into());
            }
        }
        let w: Vec<String> = s.all_witness_ords()?.iter().map(|w| format!("{w:?}")).collect();
        out.insert("witness_ords".into(), w.into());
        let i: Vec<String> = s.all_invalid_ops()?.iter().map(|w| format!("{w:?}")).collect();
        out.insert("invalid_ops".into(), i.into());
        Ok(out.into())
    }
}
