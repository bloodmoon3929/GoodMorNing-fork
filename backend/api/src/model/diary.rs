use uuid::Uuid;

use crate::constant::DefaultText;

/// One diary (권). The first diary every collector starts with is addressed
/// by an empty book id in the app; others by their 32-hex id.
#[derive(Clone, Debug)]
pub struct Diary {
    diaryId: Uuid,
    diaryTitle: String,
    firstDiary: bool,
    coverDesign: String,
}

impl Diary {
    pub fn new(diaryId: Uuid, diaryTitle: String, firstDiary: bool) -> Self {
        let coverDesign = DefaultText::CoverDesign.getText().to_owned();
        Self { diaryId, diaryTitle, firstDiary, coverDesign }
    }

    pub fn withCoverDesign(mut self, coverDesign: String) -> Self {
        self.coverDesign = coverDesign;
        self
    }

    pub fn getCoverDesign(&self) -> &str {
        &self.coverDesign
    }

    pub fn getDiaryId(&self) -> Uuid {
        self.diaryId
    }

    pub fn getDiaryTitle(&self) -> &str {
        &self.diaryTitle
    }

    pub fn isFirstDiary(&self) -> bool {
        self.firstDiary
    }

    /// The id the app uses in `?book=` and `book:<id>:...` keys.
    pub fn getBookIdentifier(&self) -> String {
        if self.firstDiary {
            return String::new();
        }
        self.diaryId.simple().to_string()
    }

    pub fn renameDiary(&mut self, newTitle: String) {
        self.diaryTitle = newTitle;
    }
}
