//! User-facing Korean messages, returned as `{"detail": ...}`. They match
//! the Python API so the Flutter app shows the same guidance.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorMessage {
    LoginRequired,
    AppOriginRequired,
    InvalidPageAddress,
    InvalidDiaryAddress,
    DiaryNotFound,
    DiaryTitleInvalid,
    DiaryLimitReached,
    PageLimitReached,
    PageTooLarge,
    PageFormatInvalid,
    PageStickerLimit,
    PagePhotoLayoutInvalid,
    PageTooDeep,
    CoverTitleInvalid,
    SafeStyleInvalid,
    SafePlacementInvalid,
    AttachmentNotFound,
    StickerNotFound,
    AssetPartInvalid,
    ProfileRequired,
    InternalFailure,
}

/// Texts in the same order as the variants above.
const MESSAGE_TEXTS: [&str; 21] = [
    "접속 링크로 먼저 로그인해 주세요.", // LoginRequired
    "앱에서 연결해 주세요.", // AppOriginRequired
    "다이어리 페이지 주소를 확인해 주세요.", // InvalidPageAddress
    "다이어리 주소를 확인해 주세요.", // InvalidDiaryAddress
    "다이어리를 찾지 못했어요.", // DiaryNotFound
    "다이어리 이름을 24자 이내로 입력해 주세요.", // DiaryTitleInvalid
    "다이어리는 25권까지 만들 수 있어요.", // DiaryLimitReached
    "다이어리 장을 더 추가할 수 없어요.", // PageLimitReached
    "페이지 내용이 너무 커요. 사진은 별도 첨부로 저장해 주세요.", // PageTooLarge
    "페이지 형식을 확인해 주세요.", // PageFormatInvalid
    "페이지에는 에셋을 60개까지 저장할 수 있어요.", // PageStickerLimit
    "사진 배치를 확인해 주세요.", // PagePhotoLayoutInvalid
    "페이지 구조가 너무 복잡해요.", // PageTooDeep
    "다이어리 표지 이름을 확인해 주세요.", // CoverTitleInvalid
    "사물함 이름·색상·크기를 확인해 주세요.", // SafeStyleInvalid
    "스티커·폴라로이드 배치를 확인해 주세요.", // SafePlacementInvalid
    "첨부 사진을 찾지 못했어요.", // AttachmentNotFound
    "스티커를 찾지 못했어요.", // StickerNotFound
    "에셋 파일 종류를 확인해 주세요.", // AssetPartInvalid
    "먼저 프로필 설정과 약관 확인을 마쳐 주세요.", // ProfileRequired
    "서버에서 문제가 생겼어요. 잠시 후 다시 시도해 주세요.", // InternalFailure
];

impl ErrorMessage {
    pub const fn getText(self) -> &'static str {
        MESSAGE_TEXTS[self as usize]
    }
}
