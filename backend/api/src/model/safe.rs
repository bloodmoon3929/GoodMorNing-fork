use serde_json::Value;

use crate::constant::DefaultText;

/// The safe on the home screen: its door style and the stickers and
/// polaroids on the door (`body` keeps the page document shape).
#[derive(Clone, Debug)]
pub struct Safe {
    safeName: String,
    doorColor: String,
    doorSize: String,
    doorDecorations: Value,
}

impl Safe {
    pub fn new(safeName: String, doorColor: String, doorSize: String, doorDecorations: Value) -> Self {
        Self { safeName, doorColor, doorSize, doorDecorations }
    }

    pub fn makeEmptySafe() -> Self {
        Self::new(
            String::new(),
            DefaultText::SafeColor.getText().to_owned(),
            DefaultText::SafeSize.getText().to_owned(),
            Value::Null,
        )
    }

    pub fn getSafeName(&self) -> &str {
        &self.safeName
    }

    pub fn getDoorColor(&self) -> &str {
        &self.doorColor
    }

    pub fn getDoorSize(&self) -> &str {
        &self.doorSize
    }

    pub fn getDoorDecorations(&self) -> &Value {
        &self.doorDecorations
    }

    pub fn repaintDoor(&mut self, doorColor: String, doorSize: String) {
        self.doorColor = doorColor;
        self.doorSize = doorSize;
    }

    pub fn renameSafe(&mut self, safeName: String) {
        self.safeName = safeName;
    }

    pub fn redecorateDoor(&mut self, doorDecorations: Value) {
        self.doorDecorations = doorDecorations;
    }
}
