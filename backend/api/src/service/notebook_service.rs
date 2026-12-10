//! Diaries, their pages, covers and the safe, for one caller. This is the
//! ViewModel the notebook controller talks to.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{COVER_DESIGN_FIELD, ErrorMessage, Limit, PageField, ResponseField};
use crate::error::{ApiError, ApiResult};
use crate::model::{BookReference, Diary, PageAddress, User};
use crate::repository::{DiaryRepository, PageRepository, ReferenceRepository, SafeRepository};
use crate::service::page_rules::{
    PageDocument, PageReference, collectReferences, parsePageDocument, presentSafe, readCoverDesign, readCoverTitle, readSafe,
};
use crate::state::AppState;

pub struct NotebookService<'state> {
    appState: &'state AppState,
    ownerId: Uuid,
}

impl<'state> NotebookService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, ownerId: caller.getUserId() }
    }

    /// `[{id: "", title}, {id: <32hex>, title}, …]`
    pub async fn listBooks(&self) -> ApiResult<Value> {
        self.diaries().ensureFirstDiary(self.ownerId).await?;
        let diaries = self.diaries().listDiaries(self.ownerId).await?;
        let books: Vec<Value> = diaries.iter().map(presentBook).collect();
        Ok(Value::Array(books))
    }

    /// The first editor's diary documents, newest first (`[]` for most).
    pub async fn listPrototypeDiaries(&self) -> ApiResult<Value> {
        let diaryBodies = self.diaries().listPrototypeDiaries(self.ownerId).await?;
        Ok(Value::Array(diaryBodies))
    }

    pub async fn createBook(&self, requestedTitle: &str) -> ApiResult<Value> {
        let diaryTitle = requestedTitle.trim();
        let titleLength = diaryTitle.chars().count();
        if titleLength == 0 || titleLength > Limit::TitleCharacters.getCount() {
            return Err(ApiError::rejectInput(ErrorMessage::DiaryTitleInvalid));
        }
        self.diaries().ensureFirstDiary(self.ownerId).await?;
        let diaryLimit = Limit::DiariesPerOwner.getValue();
        let createdDiary = self.diaries().createDiaryWithinLimit(self.ownerId, diaryTitle, diaryLimit).await?;
        let createdDiary = createdDiary.ok_or(ApiError::reportConflict(ErrorMessage::DiaryLimitReached))?;
        Ok(presentBook(&createdDiary))
    }

    /// Page keys of one diary (`?book=`), in page order.
    pub async fn listPageKeys(&self, bookIdentifier: &str) -> ApiResult<Value> {
        let bookReference = parseBookReference(bookIdentifier)?;
        let diary = self.findDiary(bookReference).await?;
        let pageNumbers = self.pages().listPageNumbers(diary.getDiaryId()).await?;
        let pageKeys: Vec<String> = pageNumbers.into_iter()
            .map(|pageNumber| PageAddress::makeDiaryPage(bookReference, pageNumber).formatPageKey())
            .collect();
        Ok(json!(pageKeys))
    }

    pub async fn appendPage(&self, bookIdentifier: &str) -> ApiResult<Value> {
        let bookReference = parseBookReference(bookIdentifier)?;
        let diary = self.findDiary(bookReference).await?;
        let pageLimit = Limit::PageNumberMaximum.getValue() as i32;
        let pageNumber = self.pages().appendEmptyPage(diary.getDiaryId(), pageLimit).await?
            .ok_or(ApiError::reportConflict(ErrorMessage::PageLimitReached))?;
        let pageKey = PageAddress::makeDiaryPage(bookReference, pageNumber).formatPageKey();
        Ok(json!({ ResponseField::Key.getText(): pageKey }))
    }

    /// The stored document, or `null` when the page was never saved.
    pub async fn readPage(&self, pageKey: &str) -> ApiResult<Value> {
        match parsePageAddress(pageKey)? {
            PageAddress::Safe => self.readSafeDocument().await,
            PageAddress::DiaryCover { bookReference } => self.readCoverDocument(bookReference).await,
            PageAddress::DiaryPage { bookReference, pageNumber } => {
                let diary = self.findDiary(bookReference).await?;
                let pageBody = self.pages().readPageBody(diary.getDiaryId(), pageNumber).await?;
                Ok(pageBody.unwrap_or(Value::Null))
            }
        }
    }

    pub async fn savePage(&self, pageKey: &str, rawBody: &[u8]) -> ApiResult<Value> {
        let pageAddress = parsePageAddress(pageKey)?;
        let pageDocument = parsePageDocument(rawBody)?;
        self.checkReferences(&pageDocument).await?;
        match pageAddress {
            PageAddress::Safe => self.saveSafeDocument(&pageDocument).await?,
            PageAddress::DiaryCover { bookReference } => self.renameCover(bookReference, &pageDocument).await?,
            PageAddress::DiaryPage { bookReference, pageNumber } => {
                let diary = self.findDiary(bookReference).await?;
                let pageBody = Value::Object(pageDocument);
                self.pages().savePageBody(diary.getDiaryId(), pageNumber, &pageBody).await?;
            }
        }
        Ok(json!({ ResponseField::Saved.getText(): true }))
    }

    async fn readSafeDocument(&self) -> ApiResult<Value> {
        let safe = SafeRepository::new(self.appState.getDatabasePool()).readSafe(self.ownerId).await?;
        Ok(safe.as_ref().map(presentSafe).unwrap_or(Value::Null))
    }

    async fn saveSafeDocument(&self, pageDocument: &PageDocument) -> ApiResult<()> {
        let safe = readSafe(pageDocument)?;
        SafeRepository::new(self.appState.getDatabasePool()).saveSafe(self.ownerId, &safe).await?;
        Ok(())
    }

    async fn readCoverDocument(&self, bookReference: BookReference) -> ApiResult<Value> {
        let diary = self.findDiary(bookReference).await?;
        Ok(json!({
            PageField::Title.getText(): diary.getDiaryTitle(),
            COVER_DESIGN_FIELD: diary.getCoverDesign(),
            PageField::Stickers.getText(): [],
            PageField::Photos.getText(): [],
        }))
    }

    async fn renameCover(&self, bookReference: BookReference, pageDocument: &PageDocument) -> ApiResult<()> {
        let coverTitle = readCoverTitle(pageDocument)?;
        let coverDesign = readCoverDesign(pageDocument)?;
        let diary = self.findDiary(bookReference).await?;
        let coverDesign = coverDesign.as_deref().unwrap_or(diary.getCoverDesign());
        self.diaries().updateCover(diary.getDiaryId(), (&coverTitle, coverDesign)).await?;
        Ok(())
    }

    async fn checkReferences(&self, pageDocument: &PageDocument) -> ApiResult<()> {
        let referenceRepository = ReferenceRepository::new(self.appState.getDatabasePool());
        for pageReference in collectReferences(pageDocument)? {
            let (available, missingMessage) = match &pageReference {
                PageReference::Attachment(fileId) => (referenceRepository.isAttachmentOwned(self.ownerId, fileId).await?, ErrorMessage::AttachmentNotFound),
                PageReference::Sticker(stickerId) => (referenceRepository.isStickerAvailable(self.ownerId, stickerId).await?, ErrorMessage::StickerNotFound),
            };
            if !available {
                return Err(ApiError::reportMissing(missingMessage));
            }
        }
        Ok(())
    }

    async fn findDiary(&self, bookReference: BookReference) -> ApiResult<Diary> {
        let otherDiaryId = match bookReference {
            BookReference::FirstDiary => return Ok(self.diaries().ensureFirstDiary(self.ownerId).await?),
            BookReference::OtherDiary(diaryId) => diaryId,
        };
        let diary = self.diaries().findOtherDiary(self.ownerId, otherDiaryId).await?;
        diary.ok_or(ApiError::reportMissing(ErrorMessage::DiaryNotFound))
    }

    fn diaries(&self) -> DiaryRepository<'state> {
        DiaryRepository::new(self.appState.getDatabasePool())
    }

    fn pages(&self) -> PageRepository<'state> {
        PageRepository::new(self.appState.getDatabasePool())
    }
}

fn presentBook(diary: &Diary) -> Value {
    json!({
        ResponseField::Identifier.getText(): diary.getBookIdentifier(),
        ResponseField::Title.getText(): diary.getDiaryTitle(),
        COVER_DESIGN_FIELD: diary.getCoverDesign(),
    })
}

fn parseBookReference(bookIdentifier: &str) -> ApiResult<BookReference> {
    BookReference::parseBookIdentifier(bookIdentifier)
        .ok_or(ApiError::rejectInput(ErrorMessage::InvalidDiaryAddress))
}

fn parsePageAddress(pageKey: &str) -> ApiResult<PageAddress> {
    PageAddress::parsePageKey(pageKey).ok_or(ApiError::rejectInput(ErrorMessage::InvalidPageAddress))
}
