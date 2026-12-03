//! How each legacy row becomes a v2 row (pure functions: no database, so
//! they are unit-tested). A mapper returns the v2 row, or the reason the
//! row is skipped; `ImportDirectory` remembers what was already placed.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{
    AssetKind, CallerKind, ContentType, DefaultText, FriendshipStatus, GoodsKey, ImportLimit, ImportText, Limit,
    MatchMethod, PageField, SAMPLE_STICKERS, SocialField, SocialProvider, StoredField,
};
use crate::model::{BookReference, ImportDirectory, PageAddress, Safe};
use crate::repository::import_target::{
    BarcodeImportRow, DiaryImportRow, FriendshipImportRow, GuestbookImportRow, IdentityImportRow, MessageImportRow,
    OwnershipImportRow, PageFileImportRow, PageImportRow, PrototypeImportRow, RetiredImportRow, SafeImportRow,
    SessionImportRow, ShareImportRow, StickerGoodsImportRow, StickerImportRow, UserImportRow, VisitImportRow,
};
use crate::repository::legacy_source::{
    LegacyAssetRow, LegacyBarcodeRow, LegacyFileRow, LegacyFriendshipRow, LegacyGoodsLinkRow, LegacyGuestbookRow,
    LegacyIdentityRow, LegacyMessageRow, LegacyOwnerRow, LegacyPageRow, LegacyProfileRow, LegacyPrototypeRow,
    LegacyPublicationRow, LegacyRetiredRow, LegacySessionRow, LegacyVisitRow,
};
use crate::service::file_rules::{isAssetIdentifier, isAttachmentIdentifier};
use crate::service::goods_rules::normalizeBarcode;
use crate::service::page_rules::readSafe;

/// The v2 row, or why the legacy row is not imported.
pub type MappedRow<Row> = Result<Row, &'static str>;

/// The legacy goods methods the v2 `sticker_goods.match_method` accepts.
const LEGACY_MATCH_METHODS: [MatchMethod; 2] = [MatchMethod::Manual, MatchMethod::Recommendation];
const FRIENDSHIP_STATUSES: [FriendshipStatus; 3] = [FriendshipStatus::Pending, FriendshipStatus::Accepted, FriendshipStatus::Closed];

/// `users.kind` for a legacy owner string: a profile makes a member,
/// `private` is the local administrator, `guest-<32 hex>` a visitor.
/// Anything else (a `member-…` owner without a profile) is not imported.
pub fn classifyLegacyOwner(legacyOwner: &str, hasProfile: bool) -> Option<&'static str> {
    if hasProfile {
        return Some(CallerKind::Member.getStoredText());
    }
    if legacyOwner == ImportText::PrivateOwner.getText() {
        return Some(ImportText::LocalKind.getText());
    }
    let visitorHex = legacyOwner.strip_prefix(ImportText::VisitorOwnerPrefix.getText());
    visitorHex.filter(|hexText| isLowerHex(hexText, ImportLimit::OwnerHexDigits.getCount()))
        .map(|_| CallerKind::Visitor.getStoredText())
}

/// A legacy SHA-256 stored as 64 lowercase hex characters, as bytes.
pub fn decodeHexDigest(hexText: &str) -> Option<Vec<u8>> {
    isLowerHex(hexText, ImportLimit::DigestHexDigits.getCount()).then(|| hex::decode(hexText).ok()).flatten()
}

pub fn truncateCharacters(text: &str, characterLimit: usize) -> String {
    text.chars().take(characterLimit).collect()
}

/// The diary page a published snapshot shows (`snapshot.page`).
pub fn readSnapshotPage(snapshot: &Value) -> Option<(BookReference, i32)> {
    let pageKey = snapshot.get(SocialField::Page.getText())?.as_str()?;
    match PageAddress::parsePageKey(pageKey)? {
        PageAddress::DiaryPage { bookReference, pageNumber } => Some((bookReference, pageNumber)),
        _ => None,
    }
}

/// The revision the app already saw, so open conversations stay valid.
pub fn readSnapshotRevision(snapshot: &Value) -> Uuid {
    let revisionText = snapshot.get(SocialField::Revision.getText()).and_then(Value::as_str).unwrap_or_default();
    Uuid::parse_str(revisionText).unwrap_or_else(|_| Uuid::new_v4())
}

/// `{page, rows, title?}`: the v2 snapshot (the revision is a column; a
/// missing title is filled with the diary title on insert).
pub fn buildShareSnapshot(snapshot: &Value) -> Value {
    let mut sharedSnapshot = Map::new();
    for field in [SocialField::Page.getText(), SocialField::Rows.getText()] {
        sharedSnapshot.insert(field.to_owned(), snapshot.get(field).cloned().unwrap_or_else(|| json!([])));
    }
    if let Some(title) = snapshot.get(PageField::Title.getText()).filter(|title| title.is_string()) {
        sharedSnapshot.insert(PageField::Title.getText().to_owned(), title.clone());
    }
    Value::Object(sharedSnapshot)
}

/// A page document with both placement lists (missing ones become empty),
/// or `None` when it exceeds the v2 limits (60 stickers, 100 photos).
pub fn normalizePageBody(pageBody: &Value) -> Option<Value> {
    let mut pageDocument = pageBody.as_object()?.clone();
    for (field, limit) in [(PageField::Stickers, Limit::PageStickers), (PageField::Photos, Limit::PagePhotos)] {
        let entries = pageDocument.entry(field.getText().to_owned()).or_insert_with(|| json!([]));
        if !entries.is_array() {
            *entries = json!([]);
        }
        if entries.as_array()?.len() > limit.getCount() {
            return None;
        }
    }
    Some(Value::Object(pageDocument))
}

/// A cover's title (≤24 characters); blank means the default title.
pub fn readBookTitle(coverBody: &Value) -> String {
    let title = coverBody.get(PageField::Title.getText()).and_then(Value::as_str).unwrap_or_default().trim();
    if title.is_empty() {
        return DefaultText::DiaryTitle.getText().to_owned();
    }
    truncateCharacters(title, Limit::TitleCharacters.getCount())
}

/// The `home-note` page as the v2 safe (same rules as saving it).
pub fn convertSafe(pageBody: &Value) -> Option<Safe> {
    let safe = readSafe(pageBody.as_object()?).ok()?;
    normalizePageBody(safe.getDoorDecorations())?;
    Some(safe)
}

/// The GTIN-14 a goods snapshot carries, when it is a valid barcode.
pub fn readLinkedGtin(goodsSnapshot: &Value) -> Option<String> {
    let barcode = goodsSnapshot.get(GoodsKey::Barcode.getText())?.as_str()?;
    normalizeBarcode(barcode).ok()
}

pub fn parseMatchMethod(methodText: &str) -> Option<&'static str> {
    LEGACY_MATCH_METHODS.iter().map(|matchMethod| matchMethod.getText()).find(|known| *known == methodText)
}

/// Goods the collector confirmed on a legacy sticker (`metadata.goods`):
/// the match method and the snapshot to keep.
pub fn readConfirmedGoods(metadata: &Value) -> Option<(&'static str, Value)> {
    let goods = metadata.get(StoredField::Goods.getText())?;
    let confirmed = goods.get(GoodsKey::ConfirmedByUser.getText()).and_then(Value::as_bool) == Some(true);
    let matchMethod = parseMatchMethod(goods.get(GoodsKey::MatchMethod.getText())?.as_str()?)?;
    let hasTitle = goods.get(GoodsKey::Title.getText()).and_then(Value::as_str).is_some_and(|title| !title.trim().is_empty());
    (confirmed && hasTitle).then(|| (matchMethod, goods.clone()))
}

/// A legacy owner as a v2 user (members keep their legacy user id).
pub fn mapOwner(importDirectory: &mut ImportDirectory, ownerRow: &LegacyOwnerRow, legacyProfile: Option<&LegacyProfileRow>, importedAt: DateTime<Utc>) -> MappedRow<UserImportRow> {
    let (legacyOwner, boundUserId, boundAt) = ownerRow;
    let userKind = classifyLegacyOwner(legacyOwner, legacyProfile.is_some()).ok_or(ImportText::UnmappedOwner.getText())?;
    let userId = importDirectory.claimUserId(legacyProfile.map(|profile| profile.0).or(*boundUserId));
    importDirectory.registerOwner(legacyOwner, userId);
    match legacyProfile {
        Some(profile) => {
            importDirectory.registerMember(profile.0, userId);
            Ok(buildMemberRow(userId, legacyOwner, profile))
        }
        None => Ok((userId, userKind, legacyOwner.clone(), None, Uuid::new_v4(), false, None, None, None, None, false, None, boundAt.unwrap_or(importedAt))),
    }
}

fn buildMemberRow(userId: Uuid, legacyOwner: &str, legacyProfile: &LegacyProfileRow) -> UserImportRow {
    let (_, _, displayName, createdAt, avatar, profileReady, termsVersion, privacyVersion, agreedAt, deleting, deletionRequestedAt, publicId) = legacyProfile;
    let shortName = Some(truncateCharacters(displayName.trim(), ImportLimit::DisplayNameCharacters.getCount())).filter(|name| !name.is_empty());
    (
        userId, CallerKind::Member.getStoredText(), legacyOwner.to_owned(), shortName, publicId.unwrap_or_else(Uuid::new_v4),
        *profileReady, termsVersion.clone(), privacyVersion.clone(), avatar.as_ref().map(hex::encode), *agreedAt, *deleting,
        *deletionRequestedAt, *createdAt,
    )
}

pub fn mapIdentity(importDirectory: &ImportDirectory, (provider, subject, legacyUserId, createdAt): &LegacyIdentityRow) -> MappedRow<IdentityImportRow> {
    let userId = importDirectory.findMember(*legacyUserId).ok_or(ImportText::NotMember.getText())?;
    let validSubject = (1..=ImportLimit::SubjectCharacters.getCount()).contains(&subject.chars().count());
    if SocialProvider::parseText(provider).is_none() || !validSubject {
        return Err(ImportText::InvalidValue.getText());
    }
    Ok((provider.clone(), subject.clone(), userId, *createdAt))
}

/// Live sessions only, so signed-in members stay signed in.
pub fn mapSession(importDirectory: &ImportDirectory, sessionRow: &LegacySessionRow, now: DateTime<Utc>) -> MappedRow<SessionImportRow> {
    let (tokenHash, legacyUserId, createdAt, expiresAt, lastSeen, revokedAt) = sessionRow;
    let userId = importDirectory.findMember(*legacyUserId).ok_or(ImportText::NotMember.getText())?;
    if revokedAt.is_some() || *expiresAt <= now {
        return Err(ImportText::Expired.getText());
    }
    decodeHexDigest(tokenHash).ok_or(ImportText::InvalidValue.getText())?;
    Ok((tokenHash.clone(), userId, *createdAt, *expiresAt, *lastSeen))
}

pub fn mapRetiredVisitor((ownerHash, expiresAt): &LegacyRetiredRow, now: DateTime<Utc>) -> MappedRow<RetiredImportRow> {
    if *expiresAt <= now {
        return Err(ImportText::Expired.getText());
    }
    decodeHexDigest(ownerHash).ok_or(ImportText::InvalidValue.getText())?;
    Ok((ownerHash.clone(), *expiresAt))
}

/// One GTIN per product barcode; the first variant with a code keeps it.
pub fn mapBarcode(seenCodes: &mut HashSet<String>, (productId, barcode): &LegacyBarcodeRow) -> MappedRow<BarcodeImportRow> {
    let gtin = normalizeBarcode(barcode).map_err(|_| ImportText::InvalidValue.getText())?;
    if !seenCodes.insert(gtin.clone()) {
        return Err(ImportText::Duplicate.getText());
    }
    Ok((gtin, *productId))
}

/// A sticker and its owner's ownership (with the bin time, if any).
pub fn mapAsset(importDirectory: &mut ImportDirectory, assetRow: &LegacyAssetRow, trashTimes: &HashMap<(String, String), DateTime<Utc>>) -> MappedRow<(StickerImportRow, OwnershipImportRow)> {
    let (assetId, assetName, assetKind, engineName, createdAt, metadata, legacyOwner) = assetRow;
    if SAMPLE_STICKERS.iter().any(|(sampleId, _, _)| sampleId == assetId) {
        return Err(ImportText::SampleSticker.getText());
    }
    let legacyOwner = legacyOwner.as_deref().unwrap_or(ImportText::PrivateOwner.getText());
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    let stickerName = truncateCharacters(assetName.trim(), ImportLimit::StickerNameCharacters.getCount());
    let validKind = [AssetKind::Sticker, AssetKind::Photo].iter().any(|knownKind| knownKind.getText() == assetKind);
    if !validKind || stickerName.is_empty() || !isAssetIdentifier(assetId) {
        return Err(ImportText::InvalidValue.getText());
    }
    importDirectory.registerSticker(assetId);
    let trashedAt = trashTimes.get(&(legacyOwner.to_owned(), assetId.clone())).copied();
    Ok(((assetId.clone(), assetKind.clone(), stickerName, engineName.clone(), ownerId, metadata.clone(), *createdAt), (assetId.clone(), ownerId, *createdAt, trashedAt)))
}

/// A goods link the collector confirmed (`asset_product_links`).
pub fn mapGoodsLink(importDirectory: &ImportDirectory, linkedStickers: &mut HashSet<(String, Uuid)>, goodsLinkRow: &LegacyGoodsLinkRow) -> MappedRow<StickerGoodsImportRow> {
    let (assetId, legacyOwner, methodText, goodsSnapshot, confirmedAt, productId) = goodsLinkRow;
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    if !importDirectory.hasSticker(assetId) {
        return Err(ImportText::MissingParent.getText());
    }
    let matchMethod = parseMatchMethod(methodText).ok_or(ImportText::InvalidValue.getText())?;
    linkedStickers.insert((assetId.clone(), ownerId));
    Ok((assetId.clone(), ownerId, *productId, readLinkedGtin(goodsSnapshot), matchMethod.to_owned(), goodsSnapshot.clone(), *confirmedAt))
}

/// Confirmed `metadata.goods` of a sticker that has no link row yet.
pub fn mapMetadataGoods(importDirectory: &ImportDirectory, linkedStickers: &HashSet<(String, Uuid)>, assetRow: &LegacyAssetRow) -> MappedRow<StickerGoodsImportRow> {
    let (assetId, _, _, _, createdAt, metadata, legacyOwner) = assetRow;
    let (matchMethod, goodsSnapshot) = readConfirmedGoods(metadata).ok_or(ImportText::InvalidValue.getText())?;
    let legacyOwner = legacyOwner.as_deref().unwrap_or(ImportText::PrivateOwner.getText());
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    if !importDirectory.hasSticker(assetId) {
        return Err(ImportText::MissingParent.getText());
    }
    if linkedStickers.contains(&(assetId.clone(), ownerId)) {
        return Err(ImportText::Duplicate.getText());
    }
    let confirmedAt = goodsSnapshot.get(GoodsKey::ConfirmedAt.getText()).and_then(Value::as_f64)
        .and_then(|seconds| DateTime::from_timestamp(seconds as i64, 0)).unwrap_or(*createdAt);
    Ok((assetId.clone(), ownerId, None, readLinkedGtin(&goodsSnapshot), matchMethod.to_owned(), goodsSnapshot, confirmedAt))
}

pub fn mapPageFile(importDirectory: &ImportDirectory, (fileId, legacyOwner, mimeType): &LegacyFileRow) -> MappedRow<PageFileImportRow> {
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    if !isAttachmentIdentifier(fileId) || ContentType::parseStoredText(mimeType).is_none() {
        return Err(ImportText::InvalidValue.getText());
    }
    Ok((fileId.clone(), ownerId, mimeType.clone()))
}

/// A diary of the very first editor (`GET /api/diaries`).
pub fn mapPrototypeDiary(importDirectory: &ImportDirectory, (diaryId, diaryBody, updatedAt, legacyOwner): &LegacyPrototypeRow) -> MappedRow<PrototypeImportRow> {
    let legacyOwner = legacyOwner.as_deref().unwrap_or(ImportText::PrivateOwner.getText());
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    if !isAssetIdentifier(diaryId) || !diaryBody.is_object() {
        return Err(ImportText::InvalidValue.getText());
    }
    Ok((diaryId.clone(), ownerId, diaryBody.clone(), *updatedAt))
}

/// The page a member published (`collector_profiles.snapshot`) as the
/// share of the diary that page belongs to.
pub fn mapPublication(importDirectory: &mut ImportDirectory, (legacyOwner, snapshot, updatedAt): &LegacyPublicationRow) -> MappedRow<ShareImportRow> {
    let ownerId = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    let (bookReference, pageNumber) = readSnapshotPage(snapshot).ok_or(ImportText::InvalidValue.getText())?;
    let diaryId = importDirectory.findDiary(ownerId, bookReference).ok_or(ImportText::MissingDiary.getText())?;
    importDirectory.registerSharedDiary(ownerId, diaryId);
    Ok((diaryId, pageNumber, buildShareSnapshot(snapshot), readSnapshotRevision(snapshot), *updatedAt))
}

pub fn mapFriendship(importDirectory: &mut ImportDirectory, friendshipRow: &LegacyFriendshipRow) -> MappedRow<FriendshipImportRow> {
    let (friendshipId, ownerA, ownerB, requestedBy, status, updatedAt) = friendshipRow;
    let [firstId, secondId, requesterId] = findUsers(importDirectory, [ownerA, ownerB, requestedBy])?;
    let validStatus = FRIENDSHIP_STATUSES.iter().any(|knownStatus| knownStatus.getText() == status);
    if firstId == secondId || !validStatus {
        return Err(ImportText::InvalidValue.getText());
    }
    importDirectory.registerFriendship(*friendshipId);
    Ok((*friendshipId, firstId.min(secondId), firstId.max(secondId), requesterId, status.clone(), *updatedAt))
}

pub fn mapMessage(importDirectory: &ImportDirectory, (messageId, friendshipId, sender, messageText, goodsTitle, sentAt): &LegacyMessageRow) -> MappedRow<MessageImportRow> {
    if !importDirectory.hasFriendship(*friendshipId) {
        return Err(ImportText::MissingParent.getText());
    }
    let senderId = importDirectory.findUser(sender).ok_or(ImportText::UnmappedOwner.getText())?;
    Ok((*messageId, *friendshipId, senderId, messageText.clone(), goodsTitle.clone(), *sentAt))
}

/// A note on one diary: `''` is the owner's first diary, else a book id.
pub fn mapGuestbookNote(importDirectory: &ImportDirectory, (diaryOwner, diaryText, visitor, note, updatedAt): &LegacyGuestbookRow) -> MappedRow<GuestbookImportRow> {
    let [ownerId, visitorId] = findUsers(importDirectory, [diaryOwner, visitor])?;
    let bookReference = BookReference::parseBookIdentifier(diaryText).ok_or(ImportText::InvalidValue.getText())?;
    let diaryId = importDirectory.findDiary(ownerId, bookReference).ok_or(ImportText::MissingDiary.getText())?;
    Ok((diaryId, visitorId, note.clone(), *updatedAt))
}

/// Legacy visits name only the owner: they land on the published diary.
pub fn mapVisit(importDirectory: &ImportDirectory, (visitor, diaryOwner, visitedAt): &LegacyVisitRow) -> MappedRow<VisitImportRow> {
    let [visitorId, ownerId] = findUsers(importDirectory, [visitor, diaryOwner])?;
    let diaryId = importDirectory.findVisitedDiary(ownerId).ok_or(ImportText::MissingDiary.getText())?;
    Ok((visitorId, diaryId, *visitedAt))
}

fn findUsers<const COUNT: usize>(importDirectory: &ImportDirectory, legacyOwners: [&String; COUNT]) -> MappedRow<[Uuid; COUNT]> {
    let mut userIds = [Uuid::nil(); COUNT];
    for (slot, legacyOwner) in legacyOwners.into_iter().enumerate() {
        userIds[slot] = importDirectory.findUser(legacyOwner).ok_or(ImportText::UnmappedOwner.getText())?;
    }
    Ok(userIds)
}

fn isLowerHex(text: &str, expectedLength: usize) -> bool {
    text.len() == expectedLength && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `notebook_pages` split into diaries (first diary + one per cover),
/// pages and safes. Covers are placed first so pages find their diary.
#[derive(Default)]
pub struct NotebookPlan {
    diaryRows: Vec<DiaryImportRow>,
    pageRows: BTreeMap<(Uuid, i32), PageImportRow>,
    safeRows: Vec<SafeImportRow>,
    firstTitles: HashMap<Uuid, String>,
    bookPositions: HashMap<Uuid, i32>,
}

impl NotebookPlan {
    /// Places a cover (`diary-cover`, `book:<id>:cover`); `None` for other keys.
    pub fn planCover(&mut self, importDirectory: &mut ImportDirectory, (legacyOwner, pageKey, pageBody, updatedAt): &LegacyPageRow) -> Option<MappedRow<()>> {
        let bookReference = match PageAddress::parsePageKey(pageKey)? {
            PageAddress::DiaryCover { bookReference } => bookReference,
            _ => return None,
        };
        let ownerId = match importDirectory.findUser(legacyOwner) {
            Some(ownerId) => ownerId,
            None => return Some(Err(ImportText::UnmappedOwner.getText())),
        };
        self.placeCover(importDirectory, (ownerId, bookReference), readBookTitle(pageBody), *updatedAt);
        Some(Ok(()))
    }

    fn placeCover(&mut self, importDirectory: &mut ImportDirectory, (ownerId, bookReference): (Uuid, BookReference), diaryTitle: String, updatedAt: DateTime<Utc>) {
        let diaryId = match bookReference {
            BookReference::FirstDiary => {
                self.firstTitles.insert(ownerId, diaryTitle);
                return;
            }
            BookReference::OtherDiary(diaryId) => diaryId,
        };
        let position = self.bookPositions.entry(ownerId).or_default();
        *position += 1;
        importDirectory.registerBook(diaryId, ownerId);
        self.diaryRows.push((diaryId, ownerId, false, diaryTitle, *position, updatedAt, updatedAt));
    }

    /// Every imported user gets the first diary (titled by its cover).
    pub fn planFirstDiaries(&mut self, importDirectory: &mut ImportDirectory, importedAt: DateTime<Utc>) {
        for ownerId in importDirectory.listUsers() {
            let diaryId = Uuid::new_v4();
            importDirectory.registerFirstDiary(ownerId, diaryId);
            let diaryTitle = self.firstTitles.remove(&ownerId).unwrap_or_else(|| DefaultText::DiaryTitle.getText().to_owned());
            self.diaryRows.push((diaryId, ownerId, true, diaryTitle, 0, importedAt, importedAt));
        }
    }

    /// Places a page or the safe; `None` for covers. `Ok(true)` when the
    /// page replaced an older row with the same address (`story:chiikawa`
    /// and `page:1` are both page 1; the newer one wins).
    pub fn planContent(&mut self, importDirectory: &ImportDirectory, (legacyOwner, pageKey, pageBody, updatedAt): &LegacyPageRow) -> Option<MappedRow<bool>> {
        let pageAddress = PageAddress::parsePageKey(pageKey);
        if matches!(pageAddress, Some(PageAddress::DiaryCover { .. })) {
            return None;
        }
        let ownerId = match importDirectory.findUser(legacyOwner) {
            Some(ownerId) => ownerId,
            None => return Some(Err(ImportText::UnmappedOwner.getText())),
        };
        Some(match pageAddress {
            Some(PageAddress::Safe) => self.placeSafe(ownerId, pageBody, *updatedAt),
            Some(PageAddress::DiaryPage { bookReference, pageNumber }) => self.placePage(importDirectory.findDiary(ownerId, bookReference), pageNumber, pageBody, *updatedAt),
            _ => Err(ImportText::InvalidValue.getText()),
        })
    }

    fn placeSafe(&mut self, ownerId: Uuid, pageBody: &Value, updatedAt: DateTime<Utc>) -> MappedRow<bool> {
        let safe = convertSafe(pageBody).ok_or(ImportText::InvalidValue.getText())?;
        let safeRow = (ownerId, safe.getSafeName().to_owned(), safe.getDoorColor().to_owned(), safe.getDoorSize().to_owned(), safe.getDoorDecorations().clone(), updatedAt);
        self.safeRows.push(safeRow);
        Ok(false)
    }

    fn placePage(&mut self, diaryId: Option<Uuid>, pageNumber: i32, pageBody: &Value, updatedAt: DateTime<Utc>) -> MappedRow<bool> {
        let diaryId = diaryId.ok_or(ImportText::MissingDiary.getText())?;
        let pageBody = normalizePageBody(pageBody).ok_or(ImportText::OverLimit.getText())?;
        let replacedPage = self.pageRows.insert((diaryId, pageNumber), (diaryId, pageNumber, pageBody, updatedAt));
        Ok(replacedPage.is_some())
    }

    pub fn getDiaryRows(&self) -> &[DiaryImportRow] {
        &self.diaryRows
    }

    pub fn listPageRows(&self) -> Vec<PageImportRow> {
        self.pageRows.values().cloned().collect()
    }

    pub fn getSafeRows(&self) -> &[SafeImportRow] {
        &self.safeRows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = "0123456789abcdef0123456789abcdef";
    const VISITOR: &str = "guest-0123456789abcdef0123456789abcdef";

    fn makeDirectory(owners: &[&str]) -> ImportDirectory {
        let mut importDirectory = ImportDirectory::default();
        for owner in owners {
            let userId = importDirectory.claimUserId(None);
            importDirectory.registerOwner(owner, userId);
        }
        importDirectory
    }

    fn makePageRow(owner: &str, pageKey: &str, pageBody: Value) -> LegacyPageRow {
        (owner.to_owned(), pageKey.to_owned(), pageBody, Utc::now())
    }

    #[test]
    fn ownerStringsAreClassified() {
        assert_eq!(classifyLegacyOwner(VISITOR, false), Some("visitor"));
        assert_eq!(classifyLegacyOwner(VISITOR, true), Some("member"));
        assert_eq!(classifyLegacyOwner("member-0123456789abcdef0123456789abcdef", true), Some("member"));
        assert_eq!(classifyLegacyOwner("private", false), Some("local"));
        assert_eq!(classifyLegacyOwner("member-0123456789abcdef0123456789abcdef", false), None);
        assert_eq!(classifyLegacyOwner("guest-0123", false), None);
        assert_eq!(classifyLegacyOwner("guest-0123456789ABCDEF0123456789ABCDEF", false), None);
    }

    #[test]
    fn membersKeepTheirLegacyUserId() {
        let mut importDirectory = ImportDirectory::default();
        let legacyUserId = Uuid::new_v4();
        let profile: LegacyProfileRow = (legacyUserId, VISITOR.into(), " 굿즈 수집가 ".into(), Utc::now(), Some(vec![0xff, 0xd8]),
            true, Some("v".into()), Some("v".into()), None, false, None, None);
        let userRow = mapOwner(&mut importDirectory, &(VISITOR.into(), Some(Uuid::new_v4()), None), Some(&profile), Utc::now()).unwrap();
        assert_eq!((userRow.0, userRow.1, userRow.3.as_deref(), userRow.8.as_deref()), (legacyUserId, "member", Some("굿즈 수집가"), Some("ffd8")));
        assert_eq!(importDirectory.findMember(legacyUserId), Some(legacyUserId));
        assert_eq!(importDirectory.findUser(VISITOR), Some(legacyUserId));
        let duplicate = mapOwner(&mut importDirectory, &("private".into(), Some(legacyUserId), None), None, Utc::now()).unwrap();
        assert_ne!(duplicate.0, legacyUserId, "a user id is never reused");
    }

    #[test]
    fn sessionHashesAreConvertedAndExpiredOnesSkipped() {
        let hashText = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        assert_eq!(decodeHexDigest(hashText).unwrap().len(), 32);
        assert_eq!(decodeHexDigest(&hashText.to_uppercase()), None);
        assert_eq!(decodeHexDigest("abc"), None);
        let mut importDirectory = ImportDirectory::default();
        let legacyUserId = Uuid::new_v4();
        importDirectory.registerMember(legacyUserId, legacyUserId);
        let now = Utc::now();
        let live: LegacySessionRow = (hashText.into(), legacyUserId, now, now + chrono::Duration::days(1), now, None);
        assert_eq!(mapSession(&importDirectory, &live, now).unwrap().1, legacyUserId);
        let revoked: LegacySessionRow = (hashText.into(), legacyUserId, now, now + chrono::Duration::days(1), now, Some(now));
        assert_eq!(mapSession(&importDirectory, &revoked, now), Err("expired"));
        let expired: LegacySessionRow = (hashText.into(), legacyUserId, now, now, now, None);
        assert_eq!(mapSession(&importDirectory, &expired, now), Err("expired"));
        let stranger: LegacySessionRow = (hashText.into(), Uuid::new_v4(), now, now + chrono::Duration::days(1), now, None);
        assert_eq!(mapSession(&importDirectory, &stranger, now), Err("not a member"));
    }

    #[test]
    fn pageKeysBecomeDiariesPagesAndTheSafe() {
        let mut importDirectory = makeDirectory(&[VISITOR]);
        let ownerId = importDirectory.findUser(VISITOR).unwrap();
        let mut notebookPlan = NotebookPlan::default();
        let rows = [
            makePageRow(VISITOR, &format!("book:{BOOK}:cover"), json!({"title": "여름 굿즈", "items": [], "diaryLayout": []})),
            makePageRow(VISITOR, "diary-cover", json!({"title": "", "items": [], "diaryLayout": []})),
            makePageRow(VISITOR, "story:chiikawa", json!({"items": [{"id": "a"}]})),
            makePageRow(VISITOR, "page:1", json!({"items": [], "diaryLayout": [{"id": "p"}]})),
            makePageRow(VISITOR, "page:3", json!({"items": [], "diaryLayout": []})),
            makePageRow(VISITOR, &format!("book:{BOOK}:page:2"), json!({"items": [], "diaryLayout": []})),
            makePageRow(VISITOR, "book:ffffffffffffffffffffffffffffffff:page:2", json!({"items": [], "diaryLayout": []})),
            makePageRow(VISITOR, "home-note", json!({"items": [{"id": "s"}], "diaryLayout": [], "cabinetStyle": {"color": "sky"}})),
            makePageRow(VISITOR, "page:01", json!({})),
        ];
        let covers: Vec<Option<MappedRow<()>>> = rows.iter().map(|row| notebookPlan.planCover(&mut importDirectory, row)).collect();
        assert_eq!(covers.iter().filter(|outcome| outcome.is_some()).count(), 2);
        notebookPlan.planFirstDiaries(&mut importDirectory, Utc::now());
        let contents: Vec<Option<MappedRow<bool>>> = rows.iter().map(|row| notebookPlan.planContent(&importDirectory, row)).collect();
        assert_eq!(contents[2], Some(Ok(false)));
        assert_eq!(contents[3], Some(Ok(true)), "page:1 replaces story:chiikawa");
        assert_eq!(contents[6], Some(Err("diary not found")));
        assert_eq!(contents[8], Some(Err("invalid value")));
        let bookId = Uuid::parse_str(BOOK).unwrap();
        let diaryTitles: Vec<(Uuid, bool, String)> = notebookPlan.getDiaryRows().iter().map(|row| (row.0, row.2, row.3.clone())).collect();
        assert!(diaryTitles.contains(&(bookId, false, "여름 굿즈".into())));
        assert!(diaryTitles.iter().any(|(_, first, title)| *first && title == "나의 수집 다이어리"));
        let pages = notebookPlan.listPageRows();
        let firstDiary = importDirectory.findDiary(ownerId, BookReference::FirstDiary).unwrap();
        let pageAddresses: Vec<(Uuid, i32)> = pages.iter().map(|row| (row.0, row.1)).collect();
        assert_eq!(pageAddresses.len(), 3);
        assert!(pageAddresses.contains(&(firstDiary, 1)) && pageAddresses.contains(&(firstDiary, 3)) && pageAddresses.contains(&(bookId, 2)));
        assert_eq!(pages.iter().find(|row| row.1 == 1).unwrap().2["diaryLayout"][0]["id"], "p");
        let safe = &notebookPlan.getSafeRows()[0];
        assert_eq!((safe.2.as_str(), safe.3.as_str()), ("sky", "large"));
        assert_eq!(safe.4["items"][0]["finish"], "sticker");
    }

    #[test]
    fn publishedSnapshotPointsAtItsDiary() {
        let mut importDirectory = makeDirectory(&[VISITOR]);
        let ownerId = importDirectory.findUser(VISITOR).unwrap();
        let bookId = Uuid::parse_str(BOOK).unwrap();
        importDirectory.registerBook(bookId, ownerId);
        importDirectory.registerFirstDiary(ownerId, Uuid::new_v4());
        let revision = Uuid::new_v4();
        let snapshot = json!({"page": format!("book:{BOOK}:page:4"), "revision": revision.to_string(), "rows": [{"kind": "sticker"}]});
        let shareRow = mapPublication(&mut importDirectory, &(VISITOR.into(), snapshot, Utc::now())).unwrap();
        assert_eq!((shareRow.0, shareRow.1, shareRow.3), (bookId, 4, revision));
        assert_eq!(shareRow.2, json!({"page": format!("book:{BOOK}:page:4"), "rows": [{"kind": "sticker"}]}));
        assert_eq!(importDirectory.findVisitedDiary(ownerId), Some(bookId));
        let firstPage = json!({"page": "story:chiikawa", "title": "공개", "rows": []});
        assert_eq!(readSnapshotPage(&firstPage), Some((BookReference::FirstDiary, 1)));
        assert_eq!(buildShareSnapshot(&firstPage)["title"], "공개");
        assert_eq!(readSnapshotPage(&json!({"page": "diary-cover"})), None);
        assert_eq!(readSnapshotPage(&json!({"rows": []})), None);
    }

    #[test]
    fn pageBodiesAreCompletedOrRejected() {
        assert_eq!(normalizePageBody(&json!({"photo": null})).unwrap(), json!({"photo": null, "items": [], "diaryLayout": []}));
        let tooMany = json!({"items": vec![json!({}); 61], "diaryLayout": []});
        assert_eq!(normalizePageBody(&tooMany), None);
        assert_eq!(normalizePageBody(&json!([])), None);
        assert_eq!(readBookTitle(&json!({"title": "가".repeat(30)})).chars().count(), 24);
    }

    #[test]
    fn goodsAndBarcodesAreChecked() {
        let mut seenCodes = HashSet::new();
        let productId = Uuid::new_v4();
        assert_eq!(mapBarcode(&mut seenCodes, &(productId, "4535123852138".into())).unwrap().0, "04535123852138");
        assert_eq!(mapBarcode(&mut seenCodes, &(productId, "04535123852138".into())), Err("duplicate"));
        assert_eq!(mapBarcode(&mut seenCodes, &(productId, "123".into())), Err("invalid value"));
        let metadata = json!({"goods": {"title": "키링", "confirmed_by_user": true, "match_method": "manual", "barcode": "4535123852138"}});
        let (matchMethod, goodsSnapshot) = readConfirmedGoods(&metadata).unwrap();
        assert_eq!((matchMethod, readLinkedGtin(&goodsSnapshot).as_deref()), ("manual", Some("04535123852138")));
        assert!(readConfirmedGoods(&json!({"goods": {"title": "키링", "match_method": "manual"}})).is_none());
        assert_eq!(parseMatchMethod("barcode"), None);
    }
}
