//! JSON shapes of the collectors routes, as the Python API returned them.

use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{CollectorPath, FriendshipStatus, PageItemField, RelationState, ResponseField, SocialField};
use crate::model::{ChatMessage, Collector, Diary, FriendRecord, GuestbookEntry, SnapshotRow, VisitRecord};
use crate::repository::SharingRow;
use crate::service::collector_service::DiaryVisibility;
use crate::service::asset_presenter::formatTimestamp;
use crate::service::diary_access::{OpenedDiary, browseReaderId, sharedReaderId};

/// `{id, name, title?}`.
pub fn presentCard(collector: &Collector, diaryTitle: Option<&str>) -> Map<String, Value> {
    let mut card = Map::new();
    card.insert(ResponseField::Identifier.getText().to_owned(), Value::from(collector.getPublicId().to_string()));
    card.insert(ResponseField::Name.getText().to_owned(), Value::from(collector.getDisplayName()));
    if let Some(diaryTitle) = diaryTitle.filter(|title| !title.is_empty()) {
        card.insert(ResponseField::Title.getText().to_owned(), Value::from(diaryTitle));
    }
    card
}

/// `{id, name, title?, reader_id}` of one diary shown on the radar.
pub fn presentRadarCard(collector: &Collector, diaryId: Uuid, diaryTitle: Option<&str>) -> Value {
    let mut card = presentCard(collector, diaryTitle);
    card.insert("reader_id".to_owned(), json!(sharedReaderId(diaryId)));
    Value::Object(card)
}

/// `[{reader_id, title}]` of the diaries a friend shows to friends.
pub fn presentFriendDiaries(diaries: &[(Uuid, String)]) -> Value {
    let diaries: Vec<Value> = diaries.iter()
        .map(|(diaryId, title)| json!({"reader_id": sharedReaderId(*diaryId), ResponseField::Title.getText(): title}))
        .collect();
    Value::Array(diaries)
}

/// `{book, title, visibility}` of one of the member's diaries.
pub fn presentSharing(row: &SharingRow) -> Value {
    let (diaryId, firstDiary, title, toFriends, onRadar, onBrowse) = row;
    let book = Diary::new(*diaryId, title.clone(), *firstDiary).getBookIdentifier();
    let visibility = DiaryVisibility::describe(*toFriends, *onRadar || *onBrowse);
    json!({"book": book, ResponseField::Title.getText(): title, "visibility": visibility.getText()})
}

pub fn presentPublication(pageKey: Option<&str>) -> Value {
    json!({ SocialField::Page.getText(): pageKey })
}

/// `{id, name, title?, self, friendship, state, revision, rows}`.
pub fn presentPublicDiary(openedDiary: &OpenedDiary, viewerId: Uuid) -> Value {
    let (owner, share) = (openedDiary.getOwner(), openedDiary.getShare());
    let openFriendship = openedDiary.getFriendship().filter(|friendship| !friendship.hasStatus(FriendshipStatus::Closed));
    let state = openedDiary.getFriendship().map_or(RelationState::Available, |friendship| friendship.describeStateFor(viewerId));
    let rows = presentSnapshotRows(openedDiary);
    let mut diary = presentCard(owner, Some(share.getSnapshot().getTitle()));
    diary.insert(SocialField::SelfView.getText().to_owned(), Value::from(owner.getUserId() == viewerId));
    diary.insert(SocialField::Friendship.getText().to_owned(), json!(openFriendship.map(|friendship| friendship.getFriendshipId().to_string())));
    diary.insert(ResponseField::State.getText().to_owned(), Value::from(state.getText()));
    diary.insert(SocialField::Revision.getText().to_owned(), Value::from(share.getRevision().to_string()));
    insertDiaryPages(&mut diary, share.getSnapshot(), rows);
    Value::Object(diary)
}

fn insertDiaryPages(diary: &mut Map<String, Value>, snapshot: &crate::model::DiarySnapshot, rows: Vec<Value>) {
    let pages: Vec<Value> = snapshot.getPages().iter().map(|page| {
        let (start, end) = page.getBounds();
        json!({"page": page.getPage(), "paper_style": page.getPaperStyle(), "rows": rows.get(start..end)})
    }).collect();
    let first = pages.first().map(|page| page["rows"].clone()).unwrap_or(Value::Array(rows));
    if !pages.is_empty() {
        diary.insert("pages".to_owned(), Value::Array(pages));
    }
    diary.insert(SocialField::Rows.getText().to_owned(), first);
}

/// Each row with its slot and `/api/collectors/diaries/{id}/image/{slot}?revision=…`.
fn presentSnapshotRows(openedDiary: &OpenedDiary) -> Vec<Value> {
    let share = openedDiary.getShare();
    let imagePrefix = format!(
        "{}{}{}",
        CollectorPath::DiariesPrefix.getText(),
        openedDiary.getReaderId(),
        CollectorPath::ImageSegment.getText()
    );
    let revisionQuery = format!("{}{}", CollectorPath::RevisionQuery.getText(), share.getRevision());
    share.getSnapshot().getRows().iter().enumerate()
        .map(|(slot, row)| presentSnapshotRow(row, slot, &format!("{imagePrefix}{slot}{revisionQuery}")))
        .collect()
}

/// `{kind, x, y, size, rotation, caption, goods_title, slot, image_path}`.
fn presentSnapshotRow(row: &SnapshotRow, slot: usize, imagePath: &str) -> Value {
    let [x, y, size, rotation] = row.getPlacement().getValues();
    json!({
        ResponseField::Kind.getText(): row.getKind(),
        PageItemField::HorizontalPosition.getText(): x,
        PageItemField::VerticalPosition.getText(): y,
        PageItemField::Size.getText(): size,
        PageItemField::Rotation.getText(): rotation,
        PageItemField::Caption.getText(): row.getCaption(),
        "tape": row.getTape(),
        SocialField::GoodsTitle.getText(): row.getGoodsTitle(),
        SocialField::Slot.getText(): slot,
        SocialField::ImagePath.getText(): imagePath,
    })
}

/// `{entries: [{name, note, own, diary_title}], own_note}`.
pub fn presentGuestbook(entries: &[GuestbookEntry], ownNote: &str) -> Value {
    let entries: Vec<Value> = entries.iter().map(|entry| json!({
        "author_id": entry.getVisitorPublicId(),
        ResponseField::Name.getText(): entry.getVisitorName(),
        SocialField::Note.getText(): entry.getNote(),
        SocialField::Own.getText(): entry.isOwnNote(),
        SocialField::DiaryTitle.getText(): entry.getDiaryTitle(),
    })).collect();
    json!({ SocialField::Entries.getText(): entries, SocialField::OwnNote.getText(): ownNote })
}

/// `{id, name, visited_at, available}`.
pub fn presentVisit(visit: &VisitRecord, onRadarNearby: bool) -> Value {
    let available = visit.isAvailable(onRadarNearby);
    let title = visit.getTitle().filter(|_| available);
    let mut card = presentCard(visit.getOwner(), title);
    let readerId = visit.getBrowseDiary().map(browseReaderId).or_else(|| visit.getSharedDiary().map(sharedReaderId));
    if let Some(readerId) = readerId {
        card.insert("reader_id".to_owned(), json!(readerId));
    }
    card.insert(SocialField::VisitedAt.getText().to_owned(), Value::from(formatTimestamp(visit.getVisitedAt())));
    card.insert(SocialField::Available.getText().to_owned(), Value::from(available));
    Value::Object(card)
}

/// `{id, name, thread, state, published}`.
pub fn presentFriend(friendRecord: &FriendRecord, viewerId: Uuid) -> Value {
    let friendship = friendRecord.getFriendship();
    let mut card = presentCard(friendRecord.getFriend(), None);
    if let Some(diaryId) = friendRecord.getBrowseDiary() {
        card.insert("reader_id".to_owned(), json!(browseReaderId(diaryId)));
    }
    card.insert(SocialField::Thread.getText().to_owned(), Value::from(friendship.getFriendshipId().to_string()));
    card.insert(ResponseField::State.getText().to_owned(), Value::from(friendship.describeStateFor(viewerId).getText()));
    card.insert(SocialField::Published.getText().to_owned(), Value::from(friendRecord.isPublished()));
    Value::Object(card)
}

/// `{id, own, text, goods_title, sent_at}`.
pub fn presentMessage(message: &ChatMessage, viewerId: Uuid) -> Value {
    json!({
        ResponseField::Identifier.getText(): message.getMessageId().to_string(),
        SocialField::Own.getText(): message.getSenderId() == viewerId,
        SocialField::Text.getText(): message.getText(),
        SocialField::GoodsTitle.getText(): message.getGoodsTitle(),
        SocialField::SentAt.getText(): formatTimestamp(message.getSentAt()),
    })
}
