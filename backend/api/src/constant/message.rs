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
    AssetNotFound,
    SampleNotDeletable,
    TrashNameMismatch,
    FileNotFound,
    PhotoTooLarge,
    AttachmentTooLarge,
    GlbInvalid,
    StickerNeedsStillPng,
    PhotoTooManyPixels,
    PhotoTooSmall,
    PhotoUnreadable,
    GifTooLarge,
    PhotoRequired,
    StickerNameRequired,
    NameTooLong,
    StickerOptionInvalid,
    StickerBoxInvalid,
    StickerQueueFull,
    PreviewBusy,
    WorkerUnavailable,
    FormInvalid,
    ForeignOrigin,
    CollectorsMembersOnly,
    RadarMembersOnly,
    CollectorNotFound,
    PublicDiaryUnavailable,
    PublicationPageMissing,
    PublicationEmpty,
    OwnGuestbookNote,
    SelfFriendRequest,
    FriendRequestClosed,
    FriendRequestLimit,
    FriendRequestMissing,
    FriendThreadOnly,
    EarlierMessageMissing,
    PublicationChanged,
    LinkedGoodsMissing,
    MessageRateLimit,
    MessageIdentifierTaken,
    RadarConsentRequired,
    RadarNoticeRequired,
    RadarDurationInvalid,
    RadarRestartTooSoon,
    RadarCapacityFull,
    RadarLeaseEnded,
    RadarUpdateTooSoon,
    RadarBodyTooLarge,
    RadarLocationInvalid,
}

/// Texts in the same order as the variants above.
const MESSAGE_TEXTS: [&str; 69] = [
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
    "에셋을 찾지 못했어요.", // AssetNotFound
    "기본 샘플 에셋은 삭제할 수 없어요.", // SampleNotDeletable
    "스티커 이름을 정확히 입력해야 삭제할 수 있어요.", // TrashNameMismatch
    "파일을 찾지 못했어요.", // FileNotFound
    "사진은 16MB 이하로 올려 주세요.", // PhotoTooLarge
    "사진 또는 GLB 파일은 16MB 이하로 올려 주세요.", // AttachmentTooLarge
    "올바른 GLB 파일이 아니에요.", // GlbInvalid
    "스티커는 정지 PNG 사진만 올릴 수 있어요.", // StickerNeedsStillPng
    "사진은 2,400만 화소 이하로 올려 주세요.", // PhotoTooManyPixels
    "사진의 가로·세로는 32px 이상이어야 합니다.", // PhotoTooSmall
    "읽을 수 없는 사진입니다. PNG, JPEG 또는 WebP 파일을 선택해 주세요.", // PhotoUnreadable
    "GIF는 가로·세로 1600px, 120프레임 이하로 올려 주세요.", // GifTooLarge
    "사진을 선택해 주세요.", // PhotoRequired
    "스티커 이름을 입력해 주세요.", // StickerNameRequired
    "이름은 60자 이내로 입력해 주세요.", // NameTooLong
    "스티커 만들기 설정을 확인해 주세요.", // StickerOptionInvalid
    "굿즈를 감싸는 사각형을 선택해 주세요.", // StickerBoxInvalid
    "만드는 중인 스티커가 많아요. 잠시 후 다시 시도해 주세요.", // StickerQueueFull
    "다른 사진을 분리하고 있어요. 잠시 후 다시 시도해 주세요.", // PreviewBusy
    "AI 처리 서버가 준비되지 않았어요. 잠시 후 다시 시도해 주세요.", // WorkerUnavailable
    "보낸 내용을 확인해 주세요.", // FormInvalid
    "다른 사이트에서 보낸 요청은 허용되지 않습니다.", // ForeignOrigin
    "수집가 교류는 프로필 설정을 마친 후 이용할 수 있어요.", // CollectorsMembersOnly
    "근처 알림은 소셜 로그인 후 켤 수 있어요.", // RadarMembersOnly
    "수집가를 찾을 수 없어요.", // CollectorNotFound
    "현재 볼 수 있는 공개 다이어리가 없어요.", // PublicDiaryUnavailable
    "편집 화면에서 장을 먼저 게시해 주세요.", // PublicationPageMissing
    "공개할 사진이나 스티커가 있는 장을 선택해 주세요.", // PublicationEmpty
    "내 방명록에는 방문 글을 남길 수 없어요.", // OwnGuestbookNote
    "자신에게 친구 요청을 할 수 없어요.", // SelfFriendRequest
    "이 수집가에게 다시 요청할 수 없어요.", // FriendRequestClosed
    "오늘 친구 요청 횟수를 모두 사용했어요.", // FriendRequestLimit
    "처리할 친구 요청을 찾을 수 없어요.", // FriendRequestMissing
    "친구와의 대화만 열 수 있어요.", // FriendThreadOnly
    "이전 대화를 찾을 수 없어요.", // EarlierMessageMissing
    "공개 장이 바뀌었어요. 다이어리에서 굿즈를 다시 선택해 주세요.", // PublicationChanged
    "연결된 상품 정보를 찾지 못했어요.", // LinkedGoodsMissing
    "메시지를 잠시 후 다시 보내 주세요.", // MessageRateLimit
    "메시지를 다시 작성해 주세요.", // MessageIdentifierTaken
    "위치 공유 동의가 필요해요.", // RadarConsentRequired
    "화면을 새로고침하고 거리·방향 공유 안내를 확인해 주세요.", // RadarNoticeRequired
    "공유 시간을 다시 선택해 주세요.", // RadarDurationInvalid
    "잠시 후 다시 켜 주세요.", // RadarRestartTooSoon
    "근처 알림이 잠시 붐비고 있어요. 나중에 다시 켜 주세요.", // RadarCapacityFull
    "위치 공유가 끝났어요. 다시 켜 주세요.", // RadarLeaseEnded
    "위치는 30초마다 확인해 주세요.", // RadarUpdateTooSoon
    "요청 크기를 확인해 주세요.", // RadarBodyTooLarge
    "위치를 확인하지 못했어요. 위치 정확도와 권한을 확인해 주세요.", // RadarLocationInvalid
];

impl ErrorMessage {
    pub const fn getText(self) -> &'static str {
        MESSAGE_TEXTS[self as usize]
    }
}
