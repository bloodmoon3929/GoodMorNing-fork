/// A product of `barcode_products.json`, the list every collector can find
/// by barcode (already normalised and checked when loaded).
#[derive(Clone, Debug)]
pub struct SeedProduct {
    gtin: String,
    title: String,
    url: String,
    source: String,
}

impl SeedProduct {
    pub fn new(gtin: String, title: String, url: String, source: String) -> Self {
        Self { gtin, title, url, source }
    }

    pub fn getGtin(&self) -> &str {
        &self.gtin
    }

    pub fn getTitle(&self) -> &str {
        &self.title
    }

    pub fn getUrl(&self) -> &str {
        &self.url
    }

    pub fn getSource(&self) -> &str {
        &self.source
    }
}

/// The seed products, loaded once at start-up, in file order.
#[derive(Clone, Debug, Default)]
pub struct SeedCatalog {
    seedProducts: Vec<SeedProduct>,
}

impl SeedCatalog {
    pub fn new(seedProducts: Vec<SeedProduct>) -> Self {
        Self { seedProducts }
    }

    pub fn getProducts(&self) -> &[SeedProduct] {
        &self.seedProducts
    }

    pub fn findProduct(&self, gtin: &str) -> Option<&SeedProduct> {
        self.seedProducts.iter().find(|seedProduct| seedProduct.gtin == gtin)
    }
}
