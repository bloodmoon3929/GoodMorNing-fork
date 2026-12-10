//! The collectors area (교류) for one member: publishing a diary page,
//! opening other collectors' published diaries and their pictures, the
//! per-diary guestbook, visits and the radar's collector list.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{AssetFile, ContentType, ErrorMessage, SocialLimit};
use crate::error::{ApiError, ApiResult};
use crate::model::{BookReference, Diary, DiarySnapshot, Member, PageAddress, SnapshotMedia, SnapshotRow};
use crate::repository::{CollectorRepository, DiaryRepository, FileStore, PageRepository, ShareRepository, readSamplePhoto};
use crate::service::collector_presenter::{
    presentCard, presentGuestbook, presentPublicDiary, presentPublication, presentRadarCard, presentSharing,
    presentVisit,
};
use crate::service::diary_access::{browseReaderId, openPublicDiary, parseIdentifier};
use crate::service::radar_service::RadarService;
use crate::service::snapshot_rules::{SnapshotCandidate, readSnapshotCandidates};
use crate::state::AppState;

pub struct CollectorService<'state> {
    appState: &'state AppState,
    member: &'state Member,
}

impl<'state> CollectorService<'state> {
    pub fn new(appState: &'state AppState, member: &'state Member) -> Self {
        Self { appState, member }
    }

    /// `{page}`: the page key of the published diary page, or `null`.
    pub async fn readPublication(&self) -> ApiResult<Value> {
        let share = self.shares().findActiveShare(self.getUserId()).await?;
        Ok(presentPublication(share.as_ref().map(|share| share.getSnapshot().getPage())))
    }

    /// Publishes one page (`page: null` withdraws the publication).
    pub async fn publishPage(&self, requestedPage: Option<&str>) -> ApiResult<Value> {
        if let Some(pageKey) = requestedPage {
            self.publishDiaryPage(pageKey).await?;
            return Ok(presentPublication(Some(pageKey)));
        }
        self.shares().withdrawAll(self.getUserId()).await?;
        Ok(presentPublication(None))
    }

    async fn publishDiaryPage(&self, pageKey: &str) -> ApiResult<()> {
        let (diaryId, pageNumber, snapshot) = self.snapshotPage(pageKey).await?;
        self.shares().publishDiary(self.getUserId(), (diaryId, pageNumber), &snapshot).await?;
        Ok(())
    }

    pub async fn readCollectorProfile(&self, publicId: &str) -> ApiResult<Value> {
        let profile = self.collectors().findByPublicId(parseIdentifier(publicId)?).await?
            .ok_or(ApiError::reportMissing(ErrorMessage::CollectorNotFound))?;
        let books = self.shares().listProfileBooks(profile.getUserId()).await?;
        let mut data = presentCard(&profile, None);
        let diaries: Vec<Value> = books.into_iter().map(|(id, title)| {
            json!({"reader_id": browseReaderId(id), "title": title})
        }).collect();
        data.insert("diaries".to_owned(), Value::Array(diaries));
        Ok(Value::Object(data))
    }

    pub async fn listBrowse(&self) -> ApiResult<Value> {
        let rows = self.shares().listBrowseShares(self.getUserId(), 100).await?;
        let mut cards = Vec::with_capacity(rows.len());
        for (owner, share) in rows {
            let own = owner.getUserId() == self.getUserId();
            let mut card = presentCard(&owner, Some(share.getSnapshot().getTitle()));
            card.insert("reader_id".to_owned(), json!(browseReaderId(share.getDiaryId())));
            card.insert("own".to_owned(), json!(own));
            cards.push(Value::Object(card));
        }
        Ok(Value::Array(cards))
    }

    pub async fn publishBrowse(&self, pageKey: &str) -> ApiResult<Value> {
        let (diaryId, _, snapshot) = self.snapshotPage(pageKey).await?;
        self.shares().publishBrowse(diaryId, &snapshot).await?;
        self.listBrowse().await
    }

    pub async fn publishBrowseBook(&self, bookId: &str) -> ApiResult<Value> {
        let reference = BookReference::parseBookIdentifier(bookId)
            .ok_or(ApiError::rejectInput(ErrorMessage::InvalidPageAddress))?;
        let diary = self.findOwnDiary(reference).await?
            .ok_or(ApiError::reportMissing(ErrorMessage::PublicationPageMissing))?;
        let snapshot = self.snapshotBook(reference, &diary).await?;
        self.shares().publishBrowse(diary.getDiaryId(), &snapshot).await?;
        self.listBrowse().await
    }

    async fn snapshotBook(&self, reference: BookReference, diary: &Diary) -> ApiResult<DiarySnapshot> {
        let pages = PageRepository::new(self.appState.getDatabasePool()).listPageBodies(diary.getDiaryId()).await?;
        let firstPage = PageAddress::makeDiaryPage(reference, 1).formatPageKey();
        let mut snapshot = DiarySnapshot::new(firstPage.clone(), diary.getDiaryTitle().to_owned(), Vec::new());
        if !pages.first().is_some_and(|(number, _)| *number == 1) {
            snapshot.addPage(firstPage, Value::Null, self.starterRows(reference).await?);
        }
        for (number, body) in pages {
            let page = PageAddress::makeDiaryPage(reference, number).formatPageKey();
            snapshot.addPage(page, publicPaperStyle(&body), self.buildSnapshotRows(&body).await?);
        }
        Ok(snapshot)
    }

    async fn starterRows(&self, reference: BookReference) -> ApiResult<Vec<SnapshotRow>> {
        if reference == BookReference::FirstDiary {
            return self.buildSnapshotRows(&starterPageBody()).await;
        }
        Ok(Vec::new())
    }

    /// Takes the owner's diary off 훔쳐보기 and, as 전체 공개 ends, off the
    /// radar and friends too (비공개). Others' diaries are untouched.
    pub async fn withdrawBrowse(&self, diaryId: Uuid) -> ApiResult<Value> {
        self.shares().withdrawBrowse(diaryId, self.getUserId()).await?;
        self.shares().unshareDiary(diaryId, self.getUserId()).await?;
        self.listBrowse().await
    }

    async fn snapshotPage(&self, pageKey: &str) -> ApiResult<(Uuid, i32, DiarySnapshot)> {
        let (bookReference, pageNumber) = parseDiaryPageKey(pageKey)?;
        let pageMissing = ApiError::reportMissing(ErrorMessage::PublicationPageMissing);
        let diary = self.findOwnDiary(bookReference).await?.ok_or(pageMissing)?;
        let pageBody = PageRepository::new(self.appState.getDatabasePool()).readPageBody(diary.getDiaryId(), pageNumber).await?;
        let pageBody = pageBody.or_else(|| (bookReference == BookReference::FirstDiary && pageNumber == 1).then(starterPageBody))
            .ok_or(ApiError::reportMissing(ErrorMessage::PublicationPageMissing))?;
        let rows = self.buildSnapshotRows(&pageBody).await?;
        if rows.is_empty() {
            return Err(ApiError::rejectInput(ErrorMessage::PublicationEmpty));
        }
        let snapshot = DiarySnapshot::new(pageKey.to_owned(), diary.getDiaryTitle().to_owned(), rows);
        Ok((diary.getDiaryId(), pageNumber, snapshot))
    }

    /// `[{book, title, visibility}]`: each of the member's diaries and who
    /// may see it (`private`, `friends`, `public`).
    pub async fn listSharing(&self) -> ApiResult<Value> {
        DiaryRepository::new(self.appState.getDatabasePool()).ensureFirstDiary(self.getUserId()).await?;
        let rows = self.shares().listSharing(self.getUserId()).await?;
        Ok(Value::Array(rows.iter().map(presentSharing).collect()))
    }

    /// Sets one diary's visibility; showing it freezes the whole diary as it
    /// is now. 전체 공개 shows it to friends, on the radar and in 훔쳐보기.
    pub async fn updateSharing(&self, bookId: &str, visibilityText: &str) -> ApiResult<Value> {
        let visibility = DiaryVisibility::parse(visibilityText).ok_or(ApiError::rejectInput(ErrorMessage::FormInvalid))?;
        let (reference, diary) = self.findSharingDiary(bookId).await?;
        self.applyVisibility(reference, &diary, visibility).await?;
        self.listSharing().await
    }

    /// Re-freezes a diary that is shown, after its pages changed.
    pub async fn refreshSharing(&self, bookId: &str) -> ApiResult<Value> {
        let (reference, diary) = self.findSharingDiary(bookId).await?;
        let rows = self.shares().listSharing(self.getUserId()).await?;
        let row = rows.iter().find(|row| row.0 == diary.getDiaryId());
        let visibility = row.map_or(DiaryVisibility::Private, |row| DiaryVisibility::describe(row.3, row.4 || row.5));
        let shown = visibility != DiaryVisibility::Private;
        if shown {
            self.applyVisibility(reference, &diary, visibility).await?;
        }
        Ok(json!({"refreshed": shown}))
    }

    async fn findSharingDiary(&self, bookId: &str) -> ApiResult<(BookReference, Diary)> {
        let reference = BookReference::parseBookIdentifier(bookId)
            .ok_or(ApiError::rejectInput(ErrorMessage::InvalidDiaryAddress))?;
        let diary = self.findOwnDiary(reference).await?.ok_or(ApiError::reportMissing(ErrorMessage::DiaryNotFound))?;
        Ok((reference, diary))
    }

    async fn applyVisibility(&self, reference: BookReference, diary: &Diary, visibility: DiaryVisibility) -> ApiResult<()> {
        let diaryId = diary.getDiaryId();
        if visibility == DiaryVisibility::Private {
            self.shares().unshareDiary(diaryId, self.getUserId()).await?;
            self.shares().withdrawBrowse(diaryId, self.getUserId()).await?;
            return Ok(());
        }
        let snapshot = self.snapshotBook(reference, diary).await?;
        let public = visibility == DiaryVisibility::Public;
        self.shares().shareDiary(diaryId, (true, public), &snapshot).await?;
        self.applyBrowse(diaryId, public, &snapshot).await
    }

    async fn applyBrowse(&self, diaryId: Uuid, public: bool, snapshot: &DiarySnapshot) -> ApiResult<()> {
        if public {
            self.shares().publishBrowse(diaryId, snapshot).await?;
            return Ok(());
        }
        self.shares().withdrawBrowse(diaryId, self.getUserId()).await?;
        Ok(())
    }

    async fn findOwnDiary(&self, bookReference: BookReference) -> ApiResult<Option<Diary>> {
        let diaries = DiaryRepository::new(self.appState.getDatabasePool());
        match bookReference {
            BookReference::FirstDiary => Ok(Some(diaries.ensureFirstDiary(self.getUserId()).await?)),
            BookReference::OtherDiary(diaryId) => Ok(diaries.findOtherDiary(self.getUserId(), diaryId).await?),
        }
    }

    async fn buildSnapshotRows(&self, pageBody: &Value) -> ApiResult<Vec<SnapshotRow>> {
        let mut rows = Vec::new();
        for candidate in readSnapshotCandidates(pageBody) {
            if let Some((media, goodsTitle)) = self.resolveMedia(&candidate).await? {
                let caption = candidate.getCaption().to_owned();
                let mut row = SnapshotRow::new(candidate.getKind().getText().to_owned(), media, candidate.getPlacement().clone(), caption);
                row.attachGoodsTitle(goodsTitle);
                row.attachTape(candidate.getTape());
                rows.push(row);
            }
        }
        Ok(rows)
    }

    /// The asset when one is named (and allowed); otherwise the attachment
    /// when it is the publisher's PNG; otherwise the sample polaroid.
    async fn resolveMedia(&self, candidate: &SnapshotCandidate) -> ApiResult<Option<(SnapshotMedia, Option<String>)>> {
        if let Some(assetId) = candidate.getAssetId() {
            let sticker = self.shares().findPublishableSticker(self.getUserId(), assetId).await?;
            return Ok(sticker.map(|goodsTitle| (SnapshotMedia::Asset(assetId.to_owned()), cleanGoodsTitle(goodsTitle))));
        }
        if let Some(fileId) = candidate.getAttachmentId() {
            if self.shares().isPublishableAttachment(self.getUserId(), fileId).await? {
                return Ok(Some((SnapshotMedia::File(fileId.to_owned()), None)));
            }
        }
        Ok(candidate.getSampleName().map(|sampleName| (SnapshotMedia::Sample(sampleName.to_owned()), None)))
    }

    /// The published diary; records a visit when it is someone else's.
    pub async fn openDiary(&self, publicIdText: &str) -> ApiResult<Value> {
        let openedDiary = openPublicDiary(self.appState, self.member, publicIdText).await?;
        if openedDiary.getOwner().getUserId() != self.getUserId() {
            let diaryId = openedDiary.getShare().getDiaryId();
            self.collectors().recordVisit(self.getUserId(), diaryId).await?;
        }
        Ok(presentPublicDiary(&openedDiary, self.getUserId()))
    }

    /// The picture of one snapshot row; 404 for another revision or slot.
    pub async fn readDiaryImage(&self, publicIdText: &str, slot: i64, revision: Uuid) -> ApiResult<(ContentType, Vec<u8>)> {
        let openedDiary = openPublicDiary(self.appState, self.member, publicIdText).await?;
        let share = openedDiary.getShare();
        let rows = share.getSnapshot().getRows();
        let row = usize::try_from(slot).ok().and_then(|index| rows.get(index)).filter(|_| share.getRevision() == revision);
        let row = row.ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))?;
        let picture = self.readMediaPicture(row.getMedia()).await?;
        picture.ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))
    }

    async fn readMediaPicture(&self, media: &SnapshotMedia) -> ApiResult<Option<(ContentType, Vec<u8>)>> {
        let files = FileStore::new(self.appState.getAppConfig().getDataDirectory());
        match media {
            SnapshotMedia::Asset(assetId) => self.readAssetPicture(&files, assetId).await,
            SnapshotMedia::File(fileId) => Ok(files.readNotebookFile(fileId).await?.map(|bytes| (ContentType::Png, bytes))),
            SnapshotMedia::Sample(sampleName) => {
                let samples = self.appState.getAppConfig().getSampleImagesDirectory();
                Ok(readSamplePhoto(samples, sampleName).await?.map(|bytes| (ContentType::Jpeg, bytes)))
            }
        }
    }

    /// `photo.gif` for a moving polaroid, otherwise `sticker.png`.
    async fn readAssetPicture(&self, files: &FileStore<'_>, assetId: &str) -> ApiResult<Option<(ContentType, Vec<u8>)>> {
        if let Some(animation) = files.readAssetFile(assetId, AssetFile::AnimatedPhoto).await? {
            return Ok(Some((ContentType::Gif, animation)));
        }
        Ok(files.readAssetFile(assetId, AssetFile::StickerImage).await?.map(|bytes| (ContentType::Png, bytes)))
    }

    /// `{entries, own_note}` of one published diary.
    pub async fn readDiaryGuestbook(&self, publicIdText: &str) -> ApiResult<Value> {
        let openedDiary = openPublicDiary(self.appState, self.member, publicIdText).await?;
        self.presentDiaryGuestbook(openedDiary.getGuestbookScope(), openedDiary.getOwner().getUserId()).await
    }

    /// Leaves, replaces or (with an empty note) removes the caller's note.
    pub async fn writeDiaryGuestbook(&self, publicIdText: &str, note: &str) -> ApiResult<Value> {
        let openedDiary = openPublicDiary(self.appState, self.member, publicIdText).await?;
        let ownerId = openedDiary.getOwner().getUserId();
        if ownerId == self.getUserId() {
            return Err(ApiError::rejectInput(ErrorMessage::OwnGuestbookNote));
        }
        let scope = openedDiary.getGuestbookScope();
        if note.is_empty() {
            self.collectors().deleteNote(scope, self.getUserId()).await?;
            return self.presentDiaryGuestbook(scope, ownerId).await;
        }
        self.collectors().saveNote(scope, self.getUserId(), note).await?;
        self.presentDiaryGuestbook(scope, ownerId).await
    }

    async fn presentDiaryGuestbook(&self, scope: (Uuid, bool), ownerId: Uuid) -> ApiResult<Value> {
        let entryLimit = SocialLimit::GuestbookEntries.getValue();
        let entries = self.collectors().listGuestbook((Some(scope), ownerId), self.getUserId(), entryLimit).await?;
        let ownNote = self.collectors().readOwnNote(scope, self.getUserId()).await?.unwrap_or_default();
        Ok(presentGuestbook(&entries, &ownNote))
    }

    /// Notes in all of the caller's own diaries.
    pub async fn readOwnGuestbook(&self) -> ApiResult<Value> {
        let entryLimit = SocialLimit::GuestbookEntries.getValue();
        let entries = self.collectors().listGuestbook((None, self.getUserId()), self.getUserId(), entryLimit).await?;
        Ok(presentGuestbook(&entries, ""))
    }

    /// `[{id, name, visited_at, available}]`, newest first.
    pub async fn listVisits(&self) -> ApiResult<Value> {
        let visits = self.collectors().listVisits(self.getUserId(), SocialLimit::ListedVisits.getValue()).await?;
        let visibleUsers = RadarService::new(self.appState, self.member).listVisibleUsers().await?;
        let presented = visits.iter().map(|visit| presentVisit(visit, visibleUsers.contains(&visit.getOwner().getUserId())));
        Ok(Value::Array(presented.collect()))
    }

    /// `[{id, name, title?, reader_id}]`: one card per diary nearby collectors
    /// show on the radar.
    pub async fn listNearbyCollectors(&self) -> ApiResult<Value> {
        let visibleUsers = RadarService::new(self.appState, self.member).listVisibleUsers().await?;
        if visibleUsers.is_empty() {
            return Ok(json!([]));
        }
        let cards = self.collectors().listRadarCards(&visibleUsers, SocialLimit::NearbyCollectors.getValue()).await?;
        Ok(Value::Array(cards.iter().map(|(collector, diaryId, title)| presentRadarCard(collector, *diaryId, title.as_deref())).collect()))
    }

    fn getUserId(&self) -> Uuid {
        self.member.getUserId()
    }

    fn shares(&self) -> ShareRepository<'state> {
        ShareRepository::new(self.appState.getDatabasePool())
    }

    fn collectors(&self) -> CollectorRepository<'state> {
        CollectorRepository::new(self.appState.getDatabasePool())
    }
}

fn starterPageBody() -> Value {
    json!({
        "items": [{"preview": {"__gmAsset": "2026_11_24_08_16"}, "caption": "토끼인형", "x": 52, "y": 44, "size": 32, "rotation": -8}],
        "diaryLayout": [{"source": "photozone", "caption": "첫 굿즈 나들이", "tape": "mint", "x": 8, "y": 10, "size": 40, "rotation": -6}]
    })
}

fn publicPaperStyle(body: &Value) -> Value {
    let style = &body["paperStyle"];
    let mut paper = serde_json::Map::new();
    for key in ["color", "pattern"] {
        if let Some(value) = style[key].as_str().filter(|value| value.len() <= 16) {
            paper.insert(key.to_owned(), json!(value));
        }
    }
    Value::Object(paper)
}

/// `story:chiikawa`, `page:N` or `book:<id>:page:N`; covers and the safe
/// cannot be published.
fn parseDiaryPageKey(pageKey: &str) -> ApiResult<(BookReference, i32)> {
    match PageAddress::parsePageKey(pageKey) {
        Some(PageAddress::DiaryPage { bookReference, pageNumber }) => Ok((bookReference, pageNumber)),
        _ => Err(ApiError::rejectInput(ErrorMessage::InvalidPageAddress)),
    }
}

/// Trimmed, non-empty, at most 300 characters.
fn cleanGoodsTitle(goodsTitle: Option<String>) -> Option<String> {
    let trimmed = goodsTitle?.trim().chars().take(SocialLimit::GoodsTitleCharacters.getCount()).collect::<String>();
    Some(trimmed).filter(|title| !title.is_empty())
}

/// Who may see a diary, chosen per diary like a social post: only the
/// owner, accepted friends, or everyone (radar, friends and 훔쳐보기).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiaryVisibility {
    Private,
    Friends,
    Public,
}

impl DiaryVisibility {
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Private, Self::Friends, Self::Public].into_iter().find(|visibility| visibility.getText() == text)
    }

    pub const fn getText(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Friends => "friends",
            Self::Public => "public",
        }
    }

    /// From the stored audiences: shown to everyone wins over friends.
    pub fn describe(toFriends: bool, toEveryone: bool) -> Self {
        [(toEveryone, Self::Public), (toFriends, Self::Friends)]
            .into_iter().find(|(shown, _)| *shown).map_or(Self::Private, |(_, visibility)| visibility)
    }
}
