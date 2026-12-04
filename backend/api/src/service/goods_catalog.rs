//! The seed product list (`backend/server/goods/barcode_products.json`),
//! loaded once at start-up with the same checks as the Python API: every
//! code is normalised to GTIN-14 and every link must be a supported shop.

use std::path::Path;

use serde_json::Value;

use crate::constant::GoodsKey;
use crate::model::{SeedCatalog, SeedProduct};
use crate::repository::document_store::readJsonDocument;
use crate::service::goods_rules::{checkProductUrl, normalizeBarcode};

/// The checked seed products; a missing file or bad row is reported and
/// skipped, never fatal.
pub fn prepareSeedCatalog(seedProductsPath: &Path) -> SeedCatalog {
    let seedRows = readJsonDocument(seedProductsPath).and_then(|document| document.as_array().cloned());
    if seedRows.is_none() {
        eprintln!("seed products not loaded from {}", seedProductsPath.display());
    }
    let seedProducts: Vec<SeedProduct> = seedRows.unwrap_or_default().iter().filter_map(convertSeedRow).collect();
    SeedCatalog::new(seedProducts)
}

fn convertSeedRow(seedRow: &Value) -> Option<SeedProduct> {
    let readText = |goodsKey: GoodsKey| seedRow.get(goodsKey.getText()).and_then(Value::as_str).map(str::to_owned);
    let gtin = normalizeBarcode(&readText(GoodsKey::Code)?).ok()?;
    let url = checkProductUrl(&readText(GoodsKey::Url)?).ok()?;
    Some(SeedProduct::new(gtin, readText(GoodsKey::Title)?, url, readText(GoodsKey::Source)?))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn shippedSeedProductsAllLoad() {
        let seedPath = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../server/goods/barcode_products.json");
        let seedCatalog = prepareSeedCatalog(&seedPath);
        assert_eq!(seedCatalog.getProducts().len(), 23);
        let pikachu = seedCatalog.findProduct("04521329188485").unwrap();
        assert_eq!(pikachu.getTitle(), "등신대 피카츄 인형 스마일");
        assert!(prepareSeedCatalog(Path::new("missing.json")).getProducts().is_empty());
    }
}
