//! The product catalog in PostgreSQL: who may manage it
//! (`catalog_admins`), the management list, edits inside one transaction
//! (`CatalogTransaction`), and the public presentation list.

use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::constant::{CallerKind, CatalogLimit, CatalogText, HistoryAction, ProductStatus};
use crate::model::{CatalogProduct, CatalogProductForm};

type ProductRow = (Uuid, String, Option<String>, Option<String>, String, i32, Option<String>, Option<String>, i64);

const PRODUCT_COLUMNS: &str = "p.id, p.title, p.brand, p.description, p.status, p.version,
    (SELECT gtin FROM product_barcodes b WHERE b.product_id = p.id ORDER BY gtin LIMIT 1),
    (SELECT url FROM product_links l WHERE l.product_id = p.id ORDER BY l.created_at, l.id LIMIT 1),
    (SELECT count(*) FROM product_barcodes b WHERE b.product_id = p.id)";

pub struct CatalogRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> CatalogRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn isCatalogAdmin(&self, userId: Uuid) -> Result<bool, sqlx::Error> {
        let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM catalog_admins WHERE user_id = $1")
            .bind(userId).fetch_optional(self.databasePool).await?;
        Ok(row.is_some())
    }

    /// Makes the member with this public id a catalog manager (CLI).
    pub async fn grantCatalogAdmin(&self, publicId: Uuid) -> Result<bool, sqlx::Error> {
        let granted = sqlx::query(
            "INSERT INTO catalog_admins(user_id) SELECT id FROM users WHERE public_id = $1 AND kind = $2 AND NOT deleting
             ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(publicId).bind(CallerKind::Member.getStoredText())
        .execute(self.databasePool).await?;
        Ok(granted.rows_affected() > 0 || self.isPublicMemberAdmin(publicId).await?)
    }

    async fn isPublicMemberAdmin(&self, publicId: Uuid) -> Result<bool, sqlx::Error> {
        let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM catalog_admins a JOIN users u ON u.id = a.user_id WHERE u.public_id = $1")
            .bind(publicId).fetch_optional(self.databasePool).await?;
        Ok(row.is_some())
    }

    /// One page (plus one row to tell whether more exist), newest first.
    pub async fn listProducts(&self, likePattern: &str, includeRetired: bool, offset: i64) -> Result<Vec<CatalogProduct>, sqlx::Error> {
        let rows: Vec<ProductRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {PRODUCT_COLUMNS} FROM products p
             WHERE ($1 OR p.status <> $2)
               AND (p.title ILIKE $3 OR COALESCE(p.brand, '') ILIKE $3
                    OR EXISTS (SELECT 1 FROM product_barcodes b WHERE b.product_id = p.id AND b.gtin ILIKE $3))
             ORDER BY p.updated_at DESC, p.id LIMIT $4 OFFSET $5"
        )))
        .bind(includeRetired).bind(ProductStatus::Retired.getText()).bind(likePattern)
        .bind(CatalogLimit::ListPage.getValue() + 1).bind(offset)
        .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().map(convertProductRow).collect())
    }

    /// Verified products with a barcode, by title: (total, first 100).
    pub async fn listVerifiedBarcodes(&self, rowLimit: i64) -> Result<(i64, Vec<(String, String)>), sqlx::Error> {
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT left(p.title, 300) AS title, b.gtin::text, count(*) OVER ()
             FROM product_barcodes b JOIN products p ON p.id = b.product_id
             WHERE p.status = $1 ORDER BY title, b.gtin LIMIT $2",
        )
        .bind(ProductStatus::Verified.getText()).bind(rowLimit)
        .fetch_all(self.databasePool).await?;
        let verifiedTotal = rows.first().map_or(0, |row| row.2);
        Ok((verifiedTotal, rows.into_iter().map(|(title, gtin, _)| (title, gtin)).collect()))
    }

    /// Starts an edit; all catalog writes are serialised by one lock.
    pub async fn beginEdit(&self) -> Result<CatalogTransaction, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(CatalogText::WriteLockKey.getText()).execute(&mut *transaction).await?;
        Ok(CatalogTransaction { transaction })
    }
}

/// One catalog edit; dropped without `commitEdit` it is rolled back.
pub struct CatalogTransaction {
    transaction: Transaction<'static, Postgres>,
}

impl CatalogTransaction {
    /// The product, locked for this edit.
    pub async fn findProduct(&mut self, productId: Uuid) -> Result<Option<CatalogProduct>, sqlx::Error> {
        let row: Option<ProductRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {PRODUCT_COLUMNS} FROM products p WHERE p.id = $1 FOR UPDATE OF p"
        )))
        .bind(productId).fetch_optional(&mut *self.transaction).await?;
        Ok(row.map(convertProductRow))
    }

    /// Whether another product already has this GTIN.
    pub async fn isGtinTaken(&mut self, gtin: &str, productId: Option<Uuid>) -> Result<bool, sqlx::Error> {
        let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM product_barcodes WHERE gtin = $1 AND product_id IS DISTINCT FROM $2")
            .bind(gtin).bind(productId).fetch_optional(&mut *self.transaction).await?;
        Ok(row.is_some())
    }

    pub async fn insertProduct(&mut self, productForm: &CatalogProductForm, productStatus: ProductStatus) -> Result<Uuid, sqlx::Error> {
        let (productId,): (Uuid,) = sqlx::query_as(
            "INSERT INTO products(title, brand, description, status, source, updated_at) VALUES($1, $2, $3, $4, $5, clock_timestamp()) RETURNING id",
        )
        .bind(productForm.getName()).bind(describeOptional(productForm.getMaker())).bind(describeOptional(productForm.getDescription()))
        .bind(productStatus.getText()).bind(CatalogText::ManualSource.getText())
        .fetch_one(&mut *self.transaction).await?;
        Ok(productId)
    }

    /// New fields and the next version.
    pub async fn updateProduct(&mut self, productId: Uuid, productForm: &CatalogProductForm, productStatus: ProductStatus) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE products SET title = $2, brand = $3, description = $4, status = $5, version = version + 1, updated_at = clock_timestamp() WHERE id = $1",
        )
        .bind(productId).bind(productForm.getName()).bind(describeOptional(productForm.getMaker()))
        .bind(describeOptional(productForm.getDescription())).bind(productStatus.getText())
        .execute(&mut *self.transaction).await?;
        Ok(())
    }

    /// The product's barcode and link become exactly the given ones.
    pub async fn replaceBarcodeAndLink(&mut self, productId: Uuid, gtin: &str, linkUrl: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM product_barcodes WHERE product_id = $1").bind(productId).execute(&mut *self.transaction).await?;
        sqlx::query("INSERT INTO product_barcodes(gtin, product_id) VALUES($1, $2)").bind(gtin).bind(productId).execute(&mut *self.transaction).await?;
        sqlx::query("DELETE FROM product_links WHERE product_id = $1").bind(productId).execute(&mut *self.transaction).await?;
        if !linkUrl.is_empty() {
            sqlx::query("INSERT INTO product_links(product_id, url) VALUES($1, $2)").bind(productId).bind(linkUrl).execute(&mut *self.transaction).await?;
        }
        Ok(())
    }

    pub async fn retireProduct(&mut self, productId: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE products SET status = $2, version = version + 1, updated_at = clock_timestamp() WHERE id = $1")
            .bind(productId).bind(ProductStatus::Retired.getText())
            .execute(&mut *self.transaction).await?;
        Ok(())
    }

    /// One `product_history` row (product fields only, never account data
    /// beyond the editor's id).
    pub async fn recordHistory(&mut self, productId: Uuid, editorId: Uuid, historyAction: HistoryAction, snapshot: &Value) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO product_history(product_id, editor_id, action, snapshot) VALUES($1, $2, $3, $4)")
            .bind(productId).bind(editorId).bind(historyAction.getText()).bind(snapshot)
            .execute(&mut *self.transaction).await?;
        Ok(())
    }

    pub async fn commitEdit(self) -> Result<(), sqlx::Error> {
        self.transaction.commit().await
    }
}

fn describeOptional(fieldText: &str) -> Option<&str> {
    Some(fieldText).filter(|text| !text.is_empty())
}

fn convertProductRow((productId, title, brand, description, status, version, gtin, linkUrl, barcodeCount): ProductRow) -> CatalogProduct {
    let mut catalogProduct = CatalogProduct::new(productId, title, status, version);
    catalogProduct.describeDetails(brand.unwrap_or_default(), description.unwrap_or_default());
    catalogProduct.attachBarcode(gtin.unwrap_or_default(), linkUrl.unwrap_or_default(), barcodeCount);
    catalogProduct
}
