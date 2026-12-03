//! Goods in PostgreSQL: what a collector linked to stickers
//! (`sticker_goods`), verified catalog products by barcode, and photo
//! searches (`goods_searches`, also used to remember UPCitemdb answers).

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{AssetKind, GoodsKey, GoodsLimit, GoodsText, ProductStatus, SearchState};
use crate::model::ResolvedGoods;

/// A verified catalog product found by barcode: id, title, first link.
pub type CatalogMatch = (Uuid, String, Option<String>, Option<bool>);

const UNIQUE_VIOLATION: &str = "23505";

pub struct GoodsRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> GoodsRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// The latest goods this collector linked with `gtin` to a sticker
    /// that is not in their bin.
    pub async fn findPersonalGoods(&self, userId: Uuid, gtin: &str) -> Result<Option<Value>, sqlx::Error> {
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT g.snapshot FROM sticker_goods g
             JOIN sticker_ownership o ON o.sticker_id = g.sticker_id AND o.user_id = g.user_id
             WHERE g.user_id = $1 AND g.gtin = $2 AND o.trashed_at IS NULL
             ORDER BY g.confirmed_at DESC, g.sticker_id DESC LIMIT 1",
        )
        .bind(userId).bind(gtin).fetch_optional(self.databasePool).await?;
        Ok(row.map(|(snapshot,)| snapshot))
    }

    /// A verified product with this GTIN and its first link.
    pub async fn findCatalogGoods(&self, gtin: &str) -> Result<Option<CatalogMatch>, sqlx::Error> {
        sqlx::query_as(
            "SELECT p.id, p.title, l.url, l.affiliate FROM product_barcodes b
             JOIN products p ON p.id = b.product_id AND p.status = $2
             LEFT JOIN LATERAL (SELECT url, affiliate FROM product_links k WHERE k.product_id = p.id
                                ORDER BY k.created_at, k.id LIMIT 1) l ON true
             WHERE b.gtin = $1",
        )
        .bind(gtin).bind(ProductStatus::Verified.getText())
        .fetch_optional(self.databasePool).await
    }

    /// The collector's UPCitemdb answer for `gtin` from the last day.
    pub async fn findRecentBarcodeAnswer(&self, userId: Uuid, gtin: &str) -> Result<Option<(Uuid, Value)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, body FROM goods_searches
             WHERE user_id = $1 AND state = $2 AND created_at >= now() - make_interval(days => $3)
               AND body ->> $4 = $5 AND body ->> $6 = $7
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(userId).bind(SearchState::Completed.getText()).bind(GoodsLimit::SearchResultDays.getValue() as i32)
        .bind(GoodsKey::Provider.getText()).bind(GoodsText::UpcProvider.getText()).bind(GoodsKey::Barcode.getText()).bind(gtin)
        .fetch_optional(self.databasePool).await
    }

    /// Remembers a UPCitemdb answer as a completed search (its id confirms
    /// the choice later); the collector's day-old searches are removed.
    pub async fn saveBarcodeAnswer(&self, userId: Uuid, answerBody: &Value) -> Result<Uuid, sqlx::Error> {
        self.removeOldSearches(Some(userId)).await?;
        let (searchId,): (Uuid,) = sqlx::query_as("INSERT INTO goods_searches(user_id, state, body) VALUES($1, $2, $3) RETURNING id")
            .bind(userId).bind(SearchState::Completed.getText()).bind(answerBody)
            .fetch_one(self.databasePool).await?;
        Ok(searchId)
    }

    /// The body of the collector's completed search from the last day.
    pub async fn findCompletedSearch(&self, userId: Uuid, searchId: Uuid) -> Result<Option<Value>, sqlx::Error> {
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT body FROM goods_searches WHERE id = $1 AND user_id = $2 AND state = $3
               AND created_at >= now() - make_interval(days => $4)",
        )
        .bind(searchId).bind(userId).bind(SearchState::Completed.getText()).bind(GoodsLimit::SearchResultDays.getValue() as i32)
        .fetch_optional(self.databasePool).await?;
        Ok(row.map(|(body,)| body))
    }

    /// A new running search, or `None` when one is already running for
    /// this collector. Day-old searches of everyone are removed first.
    pub async fn startSearch(&self, userId: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
        self.removeOldSearches(None).await?;
        let inserted = sqlx::query_as::<_, (Uuid,)>("INSERT INTO goods_searches(user_id, state) VALUES($1, $2) RETURNING id")
            .bind(userId).bind(SearchState::Running.getText())
            .fetch_one(self.databasePool).await;
        match inserted {
            Ok((searchId,)) => Ok(Some(searchId)),
            Err(sqlx::Error::Database(failure)) if failure.code().as_deref() == Some(UNIQUE_VIOLATION) => Ok(None),
            Err(failure) => Err(failure),
        }
    }

    pub async fn finishSearch(&self, searchId: Uuid, searchState: SearchState, resultBody: &Value) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE goods_searches SET state = $2, body = $3 WHERE id = $1")
            .bind(searchId).bind(searchState.getText()).bind(resultBody)
            .execute(self.databasePool).await?;
        Ok(())
    }

    /// The collector's search: state and body.
    pub async fn readSearch(&self, userId: Uuid, searchId: Uuid) -> Result<Option<(String, Value)>, sqlx::Error> {
        sqlx::query_as("SELECT state, body FROM goods_searches WHERE id = $1 AND user_id = $2")
            .bind(searchId).bind(userId).fetch_optional(self.databasePool).await
    }

    /// The metadata of a sticker the collector owns and has not binned.
    pub async fn findEditableSticker(&self, userId: Uuid, stickerId: &str) -> Result<Option<Value>, sqlx::Error> {
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT s.metadata FROM stickers s JOIN sticker_ownership o ON o.sticker_id = s.id AND o.user_id = $1
             WHERE s.id = $2 AND s.kind = $3 AND o.trashed_at IS NULL",
        )
        .bind(userId).bind(stickerId).bind(AssetKind::Sticker.getText())
        .fetch_optional(self.databasePool).await?;
        Ok(row.map(|(metadata,)| metadata))
    }

    /// Replaces (or with `None` removes) the collector's goods of a sticker.
    pub async fn replaceStickerGoods(&self, userId: Uuid, stickerId: &str, resolvedGoods: Option<&ResolvedGoods>) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("DELETE FROM sticker_goods WHERE sticker_id = $1 AND user_id = $2")
            .bind(stickerId).bind(userId).execute(&mut *transaction).await?;
        if let Some(resolvedGoods) = resolvedGoods {
            sqlx::query("INSERT INTO sticker_goods(sticker_id, user_id, product_id, gtin, match_method, snapshot) VALUES($1, $2, $3, $4, $5, $6)")
                .bind(stickerId).bind(userId).bind(resolvedGoods.getProductId()).bind(resolvedGoods.getGtin())
                .bind(resolvedGoods.getMatchMethod()).bind(resolvedGoods.describeSnapshot())
                .execute(&mut *transaction).await?;
        }
        transaction.commit().await
    }

    async fn removeOldSearches(&self, userId: Option<Uuid>) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM goods_searches WHERE ($1::uuid IS NULL OR user_id = $1) AND created_at < now() - make_interval(days => $2)")
            .bind(userId).bind(GoodsLimit::SearchResultDays.getValue() as i32)
            .execute(self.databasePool).await?;
        Ok(())
    }
}
