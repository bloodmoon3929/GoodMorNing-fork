//! Stickers and photos (`stickers`) and who owns them (`sticker_ownership`).

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{AssetKind, OwnershipOrigin, StickerEngine, StoredField};
use crate::model::Asset;

type AssetRow = (String, String, String, String, DateTime<Utc>, Value, Option<DateTime<Utc>>, Option<Value>);

const ASSET_COLUMNS: &str = "s.id, s.name, s.kind, s.engine, s.created_at, s.metadata, o.trashed_at, g.snapshot";

/// The caller's own goods for each sticker (`$1` is always the caller).
const GOODS_JOIN: &str = "LEFT JOIN sticker_goods g ON g.sticker_id = s.id AND g.user_id = $1";

pub struct AssetRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> AssetRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// The collector's own assets (bin included only when asked) and the
    /// samples, newest first.
    pub async fn listVisibleAssets(&self, ownerId: Uuid, includeTrashed: bool) -> Result<Vec<Asset>, sqlx::Error> {
        let rows: Vec<AssetRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSET_COLUMNS} FROM stickers s
             LEFT JOIN sticker_ownership o ON o.sticker_id = s.id AND o.user_id = $1 {GOODS_JOIN}
             WHERE (o.user_id IS NOT NULL AND ($2 OR o.trashed_at IS NULL)) OR s.engine = $3
             ORDER BY s.created_at DESC, s.id"
        )))
        .bind(ownerId)
        .bind(includeTrashed)
        .bind(StickerEngine::Sample.getText())
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(convertAssetRow).collect())
    }

    /// The collector's bin, most recently thrown away first.
    pub async fn listTrashedAssets(&self, ownerId: Uuid) -> Result<Vec<Asset>, sqlx::Error> {
        let rows: Vec<AssetRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSET_COLUMNS} FROM stickers s
             JOIN sticker_ownership o ON o.sticker_id = s.id AND o.user_id = $1 {GOODS_JOIN}
             WHERE o.trashed_at IS NOT NULL ORDER BY o.trashed_at DESC, s.id"
        )))
        .bind(ownerId)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(convertAssetRow).collect())
    }

    /// An asset the collector owns (even in the bin) or a sample.
    pub async fn findAccessibleAsset(&self, ownerId: Uuid, assetId: &str) -> Result<Option<Asset>, sqlx::Error> {
        let row: Option<AssetRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSET_COLUMNS} FROM stickers s
             LEFT JOIN sticker_ownership o ON o.sticker_id = s.id AND o.user_id = $1 {GOODS_JOIN}
             WHERE s.id = $2 AND (o.user_id IS NOT NULL OR s.engine = $3)"
        )))
        .bind(ownerId)
        .bind(assetId)
        .bind(StickerEngine::Sample.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(convertAssetRow))
    }

    /// Moves an owned asset to the bin; the first bin time is kept.
    pub async fn trashOwnedAsset(&self, ownerId: Uuid, assetId: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE sticker_ownership SET trashed_at = COALESCE(trashed_at, now()) WHERE user_id = $1 AND sticker_id = $2")
            .bind(ownerId)
            .bind(assetId)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }

    /// Renames an asset the owner holds; false when they do not own it.
    pub async fn renameOwnedAsset(&self, ownerId: Uuid, assetId: &str, assetName: &str) -> Result<bool, sqlx::Error> {
        let renamed = sqlx::query(
            "UPDATE stickers s SET name = $3 WHERE s.id = $2
             AND EXISTS(SELECT 1 FROM sticker_ownership o WHERE o.sticker_id = s.id AND o.user_id = $1)",
        )
        .bind(ownerId).bind(assetId).bind(assetName)
        .execute(self.databasePool).await?;
        Ok(renamed.rows_affected() == 1)
    }

    pub async fn restoreOwnedAsset(&self, ownerId: Uuid, assetId: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE sticker_ownership SET trashed_at = NULL WHERE user_id = $1 AND sticker_id = $2")
            .bind(ownerId)
            .bind(assetId)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }

    /// Stores a new asset and makes `ownerId` its creator and owner.
    pub async fn insertCreatedAsset(&self, ownerId: Uuid, asset: &Asset) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("INSERT INTO stickers(id, kind, name, engine, creator_id, metadata, created_at) VALUES($1, $2, $3, $4, $5, $6, $7)")
            .bind(asset.getAssetId()).bind(asset.getAssetKind()).bind(asset.getAssetName())
            .bind(asset.getEngineName()).bind(ownerId).bind(asset.getAssetMetadata()).bind(asset.getCreatedAt())
            .execute(&mut *transaction).await?;
        sqlx::query("INSERT INTO sticker_ownership(sticker_id, user_id, origin) VALUES($1, $2, $3)")
            .bind(asset.getAssetId()).bind(ownerId).bind(OwnershipOrigin::Created.getText())
            .execute(&mut *transaction).await?;
        transaction.commit().await
    }

    /// Adds a sample sticker once; later starts leave it untouched.
    pub async fn seedSampleSticker(&self, sampleId: &str, sampleTitle: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO stickers(id, kind, name, engine, metadata) VALUES($1, $2, $3, $4, $5)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name WHERE stickers.engine = EXCLUDED.engine",
        )
            .bind(sampleId)
            .bind(AssetKind::Sticker.getText())
            .bind(sampleTitle)
            .bind(StickerEngine::Sample.getText())
            .bind(json!({ StoredField::Sample.getText(): true }))
            .execute(self.databasePool)
            .await?;
        Ok(())
    }
}

fn convertAssetRow((assetId, assetName, assetKind, engineName, createdAt, assetMetadata, trashedAt, linkedGoods): AssetRow) -> Asset {
    let mut asset = Asset::new(assetId, assetName, assetKind, engineName, createdAt, assetMetadata);
    asset.markTrashed(trashedAt);
    asset.showLinkedGoods(linkedGoods);
    asset
}
