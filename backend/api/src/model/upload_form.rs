use std::collections::HashMap;

/// A multipart upload already read within its limits: the text fields and
/// the one file the endpoint expects.
#[derive(Clone, Debug, Default)]
pub struct UploadForm {
    textFields: HashMap<String, String>,
    uploadedFile: Option<Vec<u8>>,
}

impl UploadForm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn getTextField(&self, fieldName: &str) -> Option<&str> {
        self.textFields.get(fieldName).map(String::as_str)
    }

    pub fn getUploadedFile(&self) -> Option<&[u8]> {
        self.uploadedFile.as_deref()
    }

    pub fn recordTextField(&mut self, fieldName: String, fieldText: String) {
        self.textFields.insert(fieldName, fieldText);
    }

    pub fn attachUploadedFile(&mut self, fileBytes: Vec<u8>) {
        self.uploadedFile = Some(fileBytes);
    }
}
