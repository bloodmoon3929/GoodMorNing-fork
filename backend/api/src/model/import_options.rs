//! `goodmorning-api import-legacy [--from <url>] [--apply] [--catalog-admins <file>]`.

use std::path::{Path, PathBuf};

use crate::constant::{ImportText, LedgerText};

#[derive(Clone, Debug)]
pub struct ImportOptions {
    legacyDatabaseUrl: String,
    applyChanges: bool,
    catalogAdminsPath: PathBuf,
    ledgerDirectory: PathBuf,
}

impl ImportOptions {
    /// A dry run reading the files the Python API kept in `dataDirectory`.
    pub fn new(legacyDatabaseUrl: String, dataDirectory: &Path) -> Self {
        Self {
            legacyDatabaseUrl,
            applyChanges: false,
            catalogAdminsPath: dataDirectory.join(ImportText::CatalogAdminsFile.getText()),
            ledgerDirectory: dataDirectory.join(LedgerText::Folder.getText()),
        }
    }

    /// Reads the command arguments (after `import-legacy`); the legacy URL
    /// may instead come from `GOODMORNING_LEGACY_DATABASE_URL`.
    pub fn parseArguments(commandArguments: &[String], dataDirectory: &Path, environmentUrl: Option<String>) -> Result<Self, String> {
        let mut importOptions = Self::new(environmentUrl.unwrap_or_default(), dataDirectory);
        let mut remainingArguments = commandArguments.iter();
        while let Some(argument) = remainingArguments.next() {
            let mut takeValue = || remainingArguments.next().cloned().ok_or_else(|| ImportText::UsageMessage.getText().to_owned());
            match argument.as_str() {
                flag if flag == ImportText::ApplyFlag.getText() => importOptions.enableApply(),
                flag if flag == ImportText::FromFlag.getText() => importOptions.legacyDatabaseUrl = takeValue()?,
                flag if flag == ImportText::CatalogAdminsFlag.getText() => importOptions.pointCatalogAdminsAt(PathBuf::from(takeValue()?)),
                _ => return Err(format!("{}\n{}", ImportText::UnknownArgumentMessage.getText(), ImportText::UsageMessage.getText())),
            }
        }
        importOptions.requireSource()
    }

    fn requireSource(self) -> Result<Self, String> {
        if self.legacyDatabaseUrl.is_empty() {
            return Err(ImportText::MissingSourceMessage.getText().to_owned());
        }
        Ok(self)
    }

    pub fn enableApply(&mut self) {
        self.applyChanges = true;
    }

    pub fn pointCatalogAdminsAt(&mut self, catalogAdminsPath: PathBuf) {
        self.catalogAdminsPath = catalogAdminsPath;
    }

    pub fn getLegacyDatabaseUrl(&self) -> &str {
        &self.legacyDatabaseUrl
    }

    pub fn isApplying(&self) -> bool {
        self.applyChanges
    }

    pub fn getCatalogAdminsPath(&self) -> &Path {
        &self.catalogAdminsPath
    }

    pub fn getLedgerDirectory(&self) -> &Path {
        &self.ledgerDirectory
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str], environmentUrl: Option<&str>) -> Result<ImportOptions, String> {
        let arguments: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        ImportOptions::parseArguments(&arguments, Path::new("data"), environmentUrl.map(str::to_owned))
    }

    #[test]
    fn dryRunIsTheDefault() {
        let importOptions = parse(&["--from", "postgres://legacy"], None).unwrap();
        assert!(!importOptions.isApplying());
        assert_eq!(importOptions.getLegacyDatabaseUrl(), "postgres://legacy");
        assert_eq!(importOptions.getCatalogAdminsPath(), Path::new("data").join("catalog-admins.local.json"));
        assert_eq!(importOptions.getLedgerDirectory(), Path::new("data").join("privacy-erasure"));
    }

    #[test]
    fn applyAndEnvironmentSource() {
        let importOptions = parse(&["--apply", "--catalog-admins", "admins.json"], Some("postgres://env")).unwrap();
        assert!(importOptions.isApplying());
        assert_eq!(importOptions.getLegacyDatabaseUrl(), "postgres://env");
        assert_eq!(importOptions.getCatalogAdminsPath(), Path::new("admins.json"));
    }

    #[test]
    fn missingSourceOrUnknownFlagFails() {
        assert!(parse(&["--apply"], None).is_err());
        assert!(parse(&["--from"], None).is_err());
        assert!(parse(&["--from", "x", "--force"], None).is_err());
    }
}
