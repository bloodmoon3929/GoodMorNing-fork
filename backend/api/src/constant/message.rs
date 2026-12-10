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
    CoverDesignInvalid,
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
    AssetNameInvalid,
    SampleNotRenamable,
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
    ProviderUnsupported,
    LoginSettingsInvalid,
    SocialLoginNotReady,
    SocialLoginPreparing,
    PublicWebRequired,
    LoginRateLimited,
    LoginAttemptExpired,
    SocialLoginFailed,
    SignupBusy,
    SignupExpired,
    LoginSettingsChanged,
    MemberDeleting,
    ProfileBodyTooLarge,
    InputInvalid,
    NicknameInvalid,
    ConsentRequired,
    PhotoChoiceConflict,
    AvatarInvalid,
    SocialMembersOnly,
    AvatarMissing,
    DeletionConfirmationMismatch,
    DeletionBlockedByWork,
    BarcodeShapeInvalid,
    BarcodeCheckDigitInvalid,
    GoodsBarcodeOrCandidate,
    ProductLinkInvalid,
    ProductLinkNeedsHttps,
    ProductLinkHostUnsupported,
    GoodsLinkOrRecommendation,
    GoodsBarcodeTitleRequired,
    GoodsBarcodeUnknown,
    GoodsSearchExpired,
    GoodsCandidateMissing,
    EditableStickerMissing,
    GoodsSearchBoxInvalid,
    GoodsSearchBusy,
    GoodsSearchRunning,
    GoodsSearchMissing,
    CatalogMembersOnly,
    CatalogOriginRequired,
    CatalogAdminOnly,
    CatalogProductMissing,
    CatalogVersionConflict,
    CatalogNewWithVersion,
    CatalogBarcodeTaken,
    CatalogRetireNameMismatch,
    AdminConsoleRemoved,
}

/// Texts in the same order as the variants above.
const MESSAGE_TEXTS: [&str; 119] = [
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
    "다이어리 표지 디자인을 확인해 주세요.", // CoverDesignInvalid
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
    "에셋 이름을 1~60자로 입력해 주세요.", // AssetNameInvalid
    "기본 샘플 에셋은 이름을 바꿀 수 없어요.", // SampleNotRenamable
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
    "지원하지 않는 로그인 방식이에요.", // ProviderUnsupported
    "로그인 연결 설정을 확인하고 있어요.", // LoginSettingsInvalid
    "소셜 로그인 연결을 준비 중이에요. 잠시 후 다시 이용해 주세요.", // SocialLoginNotReady
    "소셜 로그인 연결을 준비 중이에요.", // SocialLoginPreparing
    "공개 웹 주소에서 소셜 로그인을 이용해 주세요.", // PublicWebRequired
    "로그인 요청이 많아요. 10분 뒤 다시 시도해 주세요.", // LoginRateLimited
    "로그인 요청이 만료되었어요. 앱에서 다시 시작해 주세요.", // LoginAttemptExpired
    "소셜 로그인을 확인하지 못했어요. 앱에서 다시 시도해 주세요.", // SocialLoginFailed
    "가입 요청이 많아요. 잠시 후 다시 시도해 주세요.", // SignupBusy
    "가입 요청이 만료되었어요. 다시 로그인해 주세요.", // SignupExpired
    "로그인 설정이 변경되었어요. 다시 로그인해 주세요.", // LoginSettingsChanged
    "탈퇴 자료를 정리 중이에요. 잠시 후 다시 시도해 주세요.", // MemberDeleting
    "사진은 2MB 이하로 선택해 주세요.", // ProfileBodyTooLarge
    "입력한 내용을 확인해 주세요.", // InputInvalid
    "닉네임은 글자·숫자·공백·._-를 사용해 2~20자로 정해 주세요.", // NicknameInvalid
    "현재 약관·개인정보 안내와 만 14세 이상 여부를 확인해 주세요.", // ConsentRequired
    "사진 변경 방법을 하나만 선택해 주세요.", // PhotoChoiceConflict
    "2MB 이하의 JPG·PNG·WebP 정지 사진을 선택해 주세요.", // AvatarInvalid
    "소셜 로그인 후 이용해 주세요.", // SocialMembersOnly
    "프로필 사진이 없어요.", // AvatarMissing
    "삭제 안내를 확인하고 확인 문구를 정확히 입력해 주세요.", // DeletionConfirmationMismatch
    "진행 중인 스티커·검색 작업이 끝난 뒤 탈퇴해 주세요.", // DeletionBlockedByWork
    "바코드 숫자 8자리 또는 12~14자리를 확인해 주세요.", // BarcodeShapeInvalid
    "바코드 확인 숫자가 맞지 않아요. 다시 읽거나 입력해 주세요.", // BarcodeCheckDigitInvalid
    "바코드 상품과 사진 후보 중 하나를 선택해 주세요.", // GoodsBarcodeOrCandidate
    "상품 링크를 확인해 주세요.", // ProductLinkInvalid
    "HTTPS 상품 링크를 입력해 주세요.", // ProductLinkNeedsHttps
    "네이버·쿠팡·포켓몬스토어·AmiAmi·가샤폰 등 지원 사이트의 HTTPS 상품 링크를 입력해 주세요.", // ProductLinkHostUnsupported
    "추천 상품과 직접 링크 중 하나를 선택해 주세요.", // GoodsLinkOrRecommendation
    "바코드와 함께 저장할 상품명을 입력해 주세요.", // GoodsBarcodeTitleRequired
    "이 바코드에 연결된 상품을 다시 확인해 주세요.", // GoodsBarcodeUnknown
    "검색 결과가 만료됐어요. 다시 검색해 주세요.", // GoodsSearchExpired
    "추천 목록에서 상품을 다시 선택해 주세요.", // GoodsCandidateMissing
    "수정할 수 있는 스티커를 찾지 못했어요.", // EditableStickerMissing
    "사진에서 굿즈 영역을 선택해 주세요.", // GoodsSearchBoxInvalid
    "검색 중인 사진이 많아요. 잠시 후 다시 시도해 주세요.", // GoodsSearchBusy
    "이전에 올린 사진을 검색 중이에요. 결과를 기다려 주세요.", // GoodsSearchRunning
    "검색 결과를 찾지 못했어요.", // GoodsSearchMissing
    "소셜 로그인 후 상품 관리를 이용해 주세요.", // CatalogMembersOnly
    "등록된 굿모닝 웹에서 요청해 주세요.", // CatalogOriginRequired
    "이 계정에는 상품 관리 권한이 없어요.", // CatalogAdminOnly
    "상품을 찾을 수 없어요.", // CatalogProductMissing
    "다른 곳에서 수정되었어요. 목록을 새로 불러온 뒤 다시 수정해 주세요.", // CatalogVersionConflict
    "신규 상품에는 이전 버전을 지정할 수 없어요.", // CatalogNewWithVersion
    "이미 등록된 바코드예요. 삭제된 상품도 검색해 확인해 주세요.", // CatalogBarcodeTaken
    "삭제할 상품명을 정확히 입력해 주세요.", // CatalogRetireNameMismatch
    "이 관리 기능은 서버 PC의 DB 도구를 사용해 주세요.", // AdminConsoleRemoved
];

impl ErrorMessage {
    pub const fn getText(self) -> &'static str {
        MESSAGE_TEXTS[self as usize]
    }
}
