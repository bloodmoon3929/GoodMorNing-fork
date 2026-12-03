//! `goodmorning-api import-legacy`: copies the Python API's database into
//! an empty v2 database in one transaction. Every legacy row is either
//! imported or counted as skipped with a reason; afterwards every v2 table
//! is counted. The transaction is committed only with `--apply` and when
//! all counts match; a dry run always rolls back. Files under `data/`
//! (`assets`, `notebook-files`) keep their paths, so nothing is copied.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::constant::{ImportText, LegacyTable};
use crate::model::{ImportDirectory, ImportOptions, ImportReport, SourceLine, TargetCheck};
use crate::repository::document_store::readOptionalText;
use crate::repository::import_target::{CatalogAdminImportRow, OwnershipImportRow};
use crate::repository::legacy_source::{
    LegacyAssetRow, LegacyGoodsLinkRow, LegacyOwnerRow, LegacyPageRow, LegacyProfileRow, LegacyTrashRow,
};
use crate::repository::{ImportTarget, LegacyQuery, LegacyRecordQuery, LegacySource, TargetTable};
use crate::service::erasure_ledger::{applyLedgerRecords, readLedgerRecords};
use crate::service::legacy_mapping::{
    MappedRow, NotebookPlan, mapAsset, mapBarcode, mapFriendship, mapGoodsLink, mapGuestbookNote, mapIdentity, mapMessage,
    mapMetadataGoods, mapOwner, mapPageFile, mapPrototypeDiary, mapPublication, mapRetiredVisitor, mapSession, mapVisit,
    readConfirmedGoods,
};
use crate::service::legacy_report::describeDatabaseFailure;

/// The search service's tables, copied as they are.
const CATALOG_COPIES: [(LegacyRecordQuery, LegacyTable, TargetTable); 9] = [
    (LegacyRecordQuery::CatalogMalls, LegacyTable::CatalogMalls, TargetTable::CatalogMalls),
    (LegacyRecordQuery::CatalogOffers, LegacyTable::CatalogOffers, TargetTable::CatalogOffers),
    (LegacyRecordQuery::CatalogOfferHistory, LegacyTable::CatalogOfferHistory, TargetTable::CatalogOfferHistory),
    (LegacyRecordQuery::CatalogCollectJobs, LegacyTable::CatalogCollectJobs, TargetTable::CatalogCollectJobs),
    (LegacyRecordQuery::CatalogRawListings, LegacyTable::CatalogRawListings, TargetTable::CatalogRawListings),
    (LegacyRecordQuery::CatalogQueryCache, LegacyTable::CatalogQueryCache, TargetTable::CatalogQueryCache),
    (LegacyRecordQuery::CatalogQueryOffers, LegacyTable::CatalogQueryOffers, TargetTable::CatalogQueryOffers),
    (LegacyRecordQuery::CatalogImages, LegacyTable::CatalogImages, TargetTable::CatalogImages),
    (LegacyRecordQuery::CatalogEmbeddings, LegacyTable::CatalogEmbeddings, TargetTable::CatalogEmbeddings),
];

/// `data/catalog-admins.local.json` of the Python API.
#[derive(Deserialize)]
struct CatalogAdminFile {
    #[serde(rename = "user_ids", default)]
    userIds: Vec<Uuid>,
}

/// Imports everything; refuses a v2 database that already has data.
pub async fn importLegacyDatabase(legacyPool: &PgPool, targetPool: &PgPool, importOptions: &ImportOptions) -> Result<ImportReport, String> {
    let mut importTarget = ImportTarget::begin(targetPool).await.map_err(|failure| describeDatabaseFailure(&failure))?;
    if !importTarget.isEmpty().await.map_err(|failure| describeDatabaseFailure(&failure))? {
        return Err(ImportText::NotEmptyMessage.getText().to_owned());
    }
    let mut legacyImport = LegacyImport::new(LegacySource::new(legacyPool), importTarget);
    legacyImport.importEverything(importOptions).await.map_err(|failure| describeDatabaseFailure(&failure))?;
    legacyImport.finish(importOptions).await.map_err(|failure| describeDatabaseFailure(&failure))
}

struct LegacyImport<'pool> {
    legacySource: LegacySource<'pool>,
    importTarget: ImportTarget,
    importDirectory: ImportDirectory,
    importReport: ImportReport,
    writtenRows: BTreeMap<TargetTable, i64>,
    importedAt: DateTime<Utc>,
}

impl<'pool> LegacyImport<'pool> {
    fn new(legacySource: LegacySource<'pool>, importTarget: ImportTarget) -> Self {
        Self {
            legacySource, importTarget, importDirectory: ImportDirectory::default(), importReport: ImportReport::default(),
            writtenRows: BTreeMap::new(), importedAt: Utc::now(),
        }
    }

    async fn importEverything(&mut self, importOptions: &ImportOptions) -> Result<(), sqlx::Error> {
        self.importUsers().await?;
        self.importAccounts().await?;
        self.importCatalog(importOptions.getCatalogAdminsPath()).await?;
        self.importStickers().await?;
        self.importNotebooks().await?;
        self.importCollectors().await?;
        self.checkTargets().await
    }

    async fn importUsers(&mut self) -> Result<(), sqlx::Error> {
        let profiles: Vec<LegacyProfileRow> = self.legacySource.fetchRows(LegacyQuery::Profiles).await?;
        let owners: Vec<LegacyOwnerRow> = self.legacySource.fetchRows(LegacyQuery::Owners).await?;
        let profilesByOwner: HashMap<&str, &LegacyProfileRow> = profiles.iter().map(|profile| (profile.1.as_str(), profile)).collect();
        let mut sourceLine = SourceLine::new(LegacyTable::Owners.getText(), TargetTable::Users.getTableName());
        let (importDirectory, importedAt) = (&mut self.importDirectory, self.importedAt);
        let userRows = collectMapped(&owners, &mut sourceLine, |ownerRow| {
            mapOwner(importDirectory, ownerRow, profilesByOwner.get(ownerRow.0.as_str()).copied(), importedAt)
        });
        self.writeRows(TargetTable::Users, &userRows).await?;
        self.importReport.appendSourceLine(sourceLine);
        self.countProfiles(&profiles);
        Ok(())
    }

    /// Every profile became a member (or its owner could not be imported).
    fn countProfiles(&mut self, profiles: &[LegacyProfileRow]) {
        let mut sourceLine = SourceLine::new(LegacyTable::AccountProfiles.getText(), TargetTable::Users.getTableName());
        let importDirectory = &self.importDirectory;
        collectMapped(profiles, &mut sourceLine, |profile| {
            importDirectory.findMember(profile.0).map(|_| ()).ok_or(ImportText::UnmappedOwner.getText())
        });
        self.importReport.appendSourceLine(sourceLine);
    }

    async fn importAccounts(&mut self) -> Result<(), sqlx::Error> {
        let now = self.importedAt;
        self.importTable(LegacyQuery::Identities, (LegacyTable::AuthIdentities, TargetTable::AuthIdentities), |importDirectory, identityRow| mapIdentity(importDirectory, identityRow)).await?;
        self.importTable(LegacyQuery::Sessions, (LegacyTable::AccountSessions, TargetTable::Sessions), |importDirectory, sessionRow| mapSession(importDirectory, sessionRow, now)).await?;
        self.importTable(LegacyQuery::RetiredVisitors, (LegacyTable::RetiredGuestOwners, TargetTable::RetiredVisitors), |_, retiredRow| mapRetiredVisitor(retiredRow, now)).await
    }

    async fn importCatalog(&mut self, catalogAdminsPath: &Path) -> Result<(), sqlx::Error> {
        self.copyRecords(LegacyRecordQuery::Products, (LegacyTable::CatalogProducts, TargetTable::Products)).await?;
        let mut seenCodes = HashSet::new();
        self.importTable(LegacyQuery::Barcodes, (LegacyTable::CatalogBarcodes, TargetTable::ProductBarcodes), |_, barcodeRow| mapBarcode(&mut seenCodes, barcodeRow)).await?;
        self.copyRecords(LegacyRecordQuery::ProductLinks, (LegacyTable::CatalogLinks, TargetTable::ProductLinks)).await?;
        self.copyRecords(LegacyRecordQuery::ProductHistory, (LegacyTable::CatalogAdminAudit, TargetTable::ProductHistory)).await?;
        self.importCatalogAdmins(catalogAdminsPath).await?;
        for (recordQuery, legacyTable, targetTable) in CATALOG_COPIES {
            self.copyRecords(recordQuery, (legacyTable, targetTable)).await?;
        }
        Ok(())
    }

    /// The members listed in the Python API's administrator file.
    async fn importCatalogAdmins(&mut self, catalogAdminsPath: &Path) -> Result<(), sqlx::Error> {
        let legacyUserIds = readCatalogAdminFile(catalogAdminsPath).await?;
        let mut sourceLine = SourceLine::new(LegacyTable::CatalogAdminsFile.getText(), TargetTable::CatalogAdmins.getTableName());
        let importDirectory = &self.importDirectory;
        let adminRows: Vec<CatalogAdminImportRow> = collectMapped(&legacyUserIds, &mut sourceLine, |legacyUserId| {
            importDirectory.findMember(*legacyUserId).map(|userId| (userId,)).ok_or(ImportText::NotMember.getText())
        });
        self.writeRows(TargetTable::CatalogAdmins, &adminRows).await?;
        self.importReport.appendSourceLine(sourceLine);
        Ok(())
    }

    async fn importStickers(&mut self) -> Result<(), sqlx::Error> {
        let assets: Vec<LegacyAssetRow> = self.legacySource.fetchRows(LegacyQuery::Assets).await?;
        let trashRows: Vec<LegacyTrashRow> = self.legacySource.fetchRows(LegacyQuery::Trash).await?;
        let trashTimes: HashMap<(String, String), DateTime<Utc>> = trashRows.iter()
            .map(|(legacyOwner, assetId, deletedAt)| ((legacyOwner.clone(), assetId.clone()), *deletedAt)).collect();
        let mut sourceLine = SourceLine::new(LegacyTable::Assets.getText(), TargetTable::Stickers.getTableName());
        let importDirectory = &mut self.importDirectory;
        let stickerPairs = collectMapped(&assets, &mut sourceLine, |assetRow| mapAsset(importDirectory, assetRow, &trashTimes));
        let (stickerRows, ownershipRows): (Vec<_>, Vec<_>) = stickerPairs.into_iter().unzip();
        self.writeRows(TargetTable::Stickers, &stickerRows).await?;
        self.writeRows(TargetTable::StickerOwnership, &ownershipRows).await?;
        self.importReport.appendSourceLine(sourceLine);
        self.countTrash(&trashRows, &ownershipRows);
        self.importGoods(&assets).await
    }

    /// A bin entry is imported when it became that owner's `trashed_at`.
    fn countTrash(&mut self, trashRows: &[LegacyTrashRow], ownershipRows: &[OwnershipImportRow]) {
        let trashedStickers: HashSet<(&str, Uuid)> = ownershipRows.iter()
            .filter(|ownershipRow| ownershipRow.3.is_some()).map(|ownershipRow| (ownershipRow.0.as_str(), ownershipRow.1)).collect();
        let mut sourceLine = SourceLine::new(LegacyTable::AssetTrash.getText(), TargetTable::StickerOwnership.getTableName());
        let importDirectory = &self.importDirectory;
        collectMapped(trashRows, &mut sourceLine, |(legacyOwner, assetId, _)| {
            let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
            trashedStickers.contains(&(assetId.as_str(), ownerId)).then_some(()).ok_or(ImportText::MissingParent.getText())
        });
        self.importReport.appendSourceLine(sourceLine);
    }

    /// Links first; confirmed `metadata.goods` only where no link exists.
    async fn importGoods(&mut self, assets: &[LegacyAssetRow]) -> Result<(), sqlx::Error> {
        let goodsLinks: Vec<LegacyGoodsLinkRow> = self.legacySource.fetchRows(LegacyQuery::GoodsLinks).await?;
        let (mut linkedStickers, importDirectory) = (HashSet::new(), &self.importDirectory);
        let mut linkLine = SourceLine::new(LegacyTable::AssetProductLinks.getText(), TargetTable::StickerGoods.getTableName());
        let mut goodsRows = collectMapped(&goodsLinks, &mut linkLine, |linkRow| mapGoodsLink(importDirectory, &mut linkedStickers, linkRow));
        let confirmedAssets: Vec<&LegacyAssetRow> = assets.iter().filter(|assetRow| readConfirmedGoods(&assetRow.5).is_some()).collect();
        let mut metadataLine = SourceLine::new(LegacyTable::AssetGoodsMetadata.getText(), TargetTable::StickerGoods.getTableName());
        goodsRows.extend(collectMapped(&confirmedAssets, &mut metadataLine, |assetRow| mapMetadataGoods(importDirectory, &linkedStickers, assetRow)));
        self.writeRows(TargetTable::StickerGoods, &goodsRows).await?;
        self.importReport.appendSourceLine(linkLine);
        self.importReport.appendSourceLine(metadataLine);
        Ok(())
    }

    async fn importNotebooks(&mut self) -> Result<(), sqlx::Error> {
        let pageRows: Vec<LegacyPageRow> = self.legacySource.fetchRows(LegacyQuery::Pages).await?;
        let mut sourceLine = SourceLine::new(LegacyTable::NotebookPages.getText(), ImportText::NotebookTargets.getText());
        let notebookPlan = planNotebooks(&mut self.importDirectory, &pageRows, &mut sourceLine, self.importedAt);
        self.writeRows(TargetTable::Diaries, notebookPlan.getDiaryRows()).await?;
        self.writeRows(TargetTable::DiaryPages, &notebookPlan.listPageRows()).await?;
        self.writeRows(TargetTable::Safes, notebookPlan.getSafeRows()).await?;
        self.importReport.appendSourceLine(sourceLine);
        Ok(())
    }

    /// Attachments, the first editor's diaries, publications (before the
    /// visits that land on them), friends, messages, guestbook and visits.
    async fn importCollectors(&mut self) -> Result<(), sqlx::Error> {
        self.importTable(LegacyQuery::Files, (LegacyTable::NotebookFiles, TargetTable::PageFiles), |importDirectory, fileRow| mapPageFile(importDirectory, fileRow)).await?;
        self.importTable(LegacyQuery::Prototypes, (LegacyTable::PrototypeDiaries, TargetTable::PrototypeDiaries), |importDirectory, diaryRow| mapPrototypeDiary(importDirectory, diaryRow)).await?;
        self.importTable(LegacyQuery::Publications, (LegacyTable::CollectorProfiles, TargetTable::DiaryShares), mapPublication).await?;
        self.importTable(LegacyQuery::Friendships, (LegacyTable::CollectorFriendships, TargetTable::Friendships), mapFriendship).await?;
        self.importTable(LegacyQuery::Messages, (LegacyTable::CollectorMessages, TargetTable::Messages), |importDirectory, messageRow| mapMessage(importDirectory, messageRow)).await?;
        self.importTable(LegacyQuery::Guestbook, (LegacyTable::CollectorGuestbook, TargetTable::Guestbook), |importDirectory, noteRow| mapGuestbookNote(importDirectory, noteRow)).await?;
        self.importTable(LegacyQuery::Visits, (LegacyTable::CollectorVisits, TargetTable::DiaryVisits), |importDirectory, visitRow| mapVisit(importDirectory, visitRow)).await
    }

    /// Reads one legacy table, maps every row and writes the result.
    async fn importTable<Legacy, Row>(&mut self, legacyQuery: LegacyQuery, (legacyTable, targetTable): (LegacyTable, TargetTable), mut mapRow: impl FnMut(&mut ImportDirectory, &Legacy) -> MappedRow<Row>) -> Result<(), sqlx::Error>
    where
        Legacy: for<'row> FromRow<'row, PgRow> + Send + Unpin,
        Row: Serialize,
    {
        let legacyRows: Vec<Legacy> = self.legacySource.fetchRows(legacyQuery).await?;
        let mut sourceLine = SourceLine::new(legacyTable.getText(), targetTable.getTableName());
        let importDirectory = &mut self.importDirectory;
        let mappedRows = collectMapped(&legacyRows, &mut sourceLine, |legacyRow| mapRow(importDirectory, legacyRow));
        self.writeRows(targetTable, &mappedRows).await?;
        self.importReport.appendSourceLine(sourceLine);
        Ok(())
    }

    /// Copies a table whose legacy query already speaks v2 column names.
    async fn copyRecords(&mut self, recordQuery: LegacyRecordQuery, (legacyTable, targetTable): (LegacyTable, TargetTable)) -> Result<(), sqlx::Error> {
        let records = self.legacySource.fetchRecords(recordQuery).await?;
        let mut sourceLine = SourceLine::new(legacyTable.getText(), targetTable.getTableName());
        records.iter().for_each(|_| sourceLine.countImported());
        self.writeRows(targetTable, &records).await?;
        self.importReport.appendSourceLine(sourceLine);
        Ok(())
    }

    async fn writeRows<Row: Serialize>(&mut self, targetTable: TargetTable, rows: &[Row]) -> Result<(), sqlx::Error> {
        self.importTarget.insertRows(targetTable, rows).await?;
        *self.writtenRows.entry(targetTable).or_default() += rows.len() as i64;
        Ok(())
    }

    /// Counts every v2 table the import wrote.
    async fn checkTargets(&mut self) -> Result<(), sqlx::Error> {
        for (targetTable, writtenRows) in self.writtenRows.clone() {
            let foundRows = self.importTarget.countRows(targetTable).await?;
            self.importReport.appendTargetCheck(TargetCheck::new(targetTable.getTableName(), writtenRows, foundRows));
        }
        Ok(())
    }

    /// Re-applies the erasure ledger, then commits (`--apply` and all
    /// counts matching) or rolls back.
    async fn finish(mut self, importOptions: &ImportOptions) -> Result<ImportReport, sqlx::Error> {
        let ledgerRecords = readLedgerRecords(importOptions.getLedgerDirectory()).await?;
        applyLedgerRecords(self.importTarget.getConnection(), &ledgerRecords).await?;
        self.importReport.recordLedgerRecords(ledgerRecords.len());
        if !(importOptions.isApplying() && self.importReport.isConsistent()) {
            self.importTarget.rollback().await?;
            return Ok(self.importReport);
        }
        self.importTarget.commit().await?;
        self.importReport.markCommitted();
        Ok(self.importReport)
    }
}

/// Maps rows, counting each as imported or skipped (with its reason).
fn collectMapped<Legacy, Row>(legacyRows: &[Legacy], sourceLine: &mut SourceLine, mut mapRow: impl FnMut(&Legacy) -> MappedRow<Row>) -> Vec<Row> {
    let mut mappedRows = Vec::new();
    for legacyRow in legacyRows {
        match mapRow(legacyRow) {
            Ok(mappedRow) => {
                sourceLine.countImported();
                mappedRows.push(mappedRow);
            }
            Err(skipReason) => sourceLine.countSkipped(skipReason),
        }
    }
    mappedRows
}

/// Covers first (diaries), then every user's first diary, then pages and safes.
fn planNotebooks(importDirectory: &mut ImportDirectory, pageRows: &[LegacyPageRow], sourceLine: &mut SourceLine, importedAt: DateTime<Utc>) -> NotebookPlan {
    let mut notebookPlan = NotebookPlan::default();
    for pageRow in pageRows {
        if let Some(coverOutcome) = notebookPlan.planCover(importDirectory, pageRow) {
            countOutcome(sourceLine, coverOutcome.map(|_| false));
        }
    }
    notebookPlan.planFirstDiaries(importDirectory, importedAt);
    for pageRow in pageRows {
        if let Some(contentOutcome) = notebookPlan.planContent(importDirectory, pageRow) {
            countOutcome(sourceLine, contentOutcome);
        }
    }
    notebookPlan
}

fn countOutcome(sourceLine: &mut SourceLine, outcome: MappedRow<bool>) {
    match outcome {
        Ok(replacedOlder) => {
            sourceLine.countImported();
            if replacedOlder {
                sourceLine.reclassifyAsSkipped(ImportText::Duplicate.getText());
            }
        }
        Err(skipReason) => sourceLine.countSkipped(skipReason),
    }
}

async fn readCatalogAdminFile(catalogAdminsPath: &Path) -> Result<Vec<Uuid>, sqlx::Error> {
    let fileText = match readOptionalText(catalogAdminsPath).await? {
        Some(fileText) => fileText,
        None => return Ok(Vec::new()),
    };
    let adminFile: CatalogAdminFile = serde_json::from_str(fileText.trim_start_matches('\u{feff}'))
        .map_err(|_| sqlx::Error::Protocol(ImportText::CatalogAdminsUnreadableMessage.getText().to_owned()))?;
    Ok(adminFile.userIds)
}
