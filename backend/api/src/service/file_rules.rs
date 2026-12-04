//! Which stored files may be asked for, and how attachments are named.

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::constant::{AssetFile, SERVED_ASSET_FILES};

const ASSET_IDENTIFIER_MAXIMUM: usize = 80;
const ATTACHMENT_IDENTIFIER_LENGTH: usize = 64;

/// One of the allowed files `/files/{id}/{file}` serves; anything else is 404.
pub fn parseServedAssetFile(fileName: &str) -> Option<AssetFile> {
    SERVED_ASSET_FILES.into_iter().find(|assetFile| assetFile.getText() == fileName)
}

/// Sticker ids: 1–80 letters, digits, `_` or `-` (same as `stickers.id`).
pub fn isAssetIdentifier(assetId: &str) -> bool {
    (1..=ASSET_IDENTIFIER_MAXIMUM).contains(&assetId.len())
        && assetId.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// Attachment ids are 64 lowercase hex digits.
pub fn isAttachmentIdentifier(fileId: &str) -> bool {
    fileId.len() == ATTACHMENT_IDENTIFIER_LENGTH && fileId.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// sha256(owner id + NUL + content): the same file uploaded twice by one
/// collector gets one id; two collectors never share an id.
pub fn calculateAttachmentId(ownerId: Uuid, fileBytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ownerId.simple().to_string().as_bytes());
    hasher.update([0u8]);
    hasher.update(fileBytes);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onlyWhitelistedFilesAreServed() {
        for fileName in ["sticker.glb", "sticker.png", "normal.png", "sticker.json", "sticker.ply", "sticker.splat", "process.jpg"] {
            assert_eq!(parseServedAssetFile(fileName).map(AssetFile::getText), Some(fileName));
        }
        for fileName in ["source.png", "photo.gif", "../access.key", "sticker.PNG", ""] {
            assert!(parseServedAssetFile(fileName).is_none(), "{fileName} must not be served");
        }
    }

    #[test]
    fn identifiersAreChecked() {
        assert!(isAssetIdentifier("2026_11_24_08_15"));
        assert!(isAssetIdentifier("0123456789abcdef0123456789abcdef"));
        assert!(!isAssetIdentifier("../etc"));
        assert!(!isAssetIdentifier(""));
        assert!(!isAssetIdentifier(&"a".repeat(81)));
        assert!(isAttachmentIdentifier(&"ab".repeat(32)));
        assert!(!isAttachmentIdentifier(&"AB".repeat(32)));
    }

    #[test]
    fn attachmentIdDependsOnOwnerAndContent() {
        let firstOwner = Uuid::from_u128(1);
        let secondOwner = Uuid::from_u128(2);
        let firstId = calculateAttachmentId(firstOwner, b"same");
        assert_eq!(firstId, calculateAttachmentId(firstOwner, b"same"));
        assert_ne!(firstId, calculateAttachmentId(secondOwner, b"same"));
        assert!(isAttachmentIdentifier(&firstId));
        // Python: hashlib.sha256(b'00000000000000000000000000000001' + b'\0' + b'same').hexdigest()
        assert_eq!(firstId, hex::encode(Sha256::digest(b"00000000000000000000000000000001\0same")));
    }
}
