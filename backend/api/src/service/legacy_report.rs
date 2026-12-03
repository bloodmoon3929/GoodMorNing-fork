//! The import report as plain text tables (counts and skip reasons only).

use std::fmt::Write as _;

use crate::model::{ImportReport, SourceLine, TargetCheck};

const SOURCE_HEADER: [&str; 5] = ["legacy table", "rows", "imported", "skipped", "v2 table"];
const TARGET_HEADER: [&str; 4] = ["v2 table", "written", "found", "check"];
const CHECK_PASSED: &str = "ok";
const CHECK_FAILED: &str = "MISMATCH";
const LEDGER_LINE: &str = "privacy erasure ledger records applied";

pub fn formatImportReport(importReport: &ImportReport) -> String {
    let mut reportText = String::new();
    let _ = writeln!(reportText, "{:<32} {:>8} {:>9} {:>8}  {}", SOURCE_HEADER[0], SOURCE_HEADER[1], SOURCE_HEADER[2], SOURCE_HEADER[3], SOURCE_HEADER[4]);
    for sourceLine in importReport.getSourceLines() {
        reportText.push_str(&formatSourceLine(sourceLine));
    }
    let _ = writeln!(reportText, "\n{:<24} {:>8} {:>8}  {}", TARGET_HEADER[0], TARGET_HEADER[1], TARGET_HEADER[2], TARGET_HEADER[3]);
    for targetCheck in importReport.getTargetChecks() {
        reportText.push_str(&formatTargetCheck(targetCheck));
    }
    let _ = writeln!(reportText, "\n{LEDGER_LINE}: {}", importReport.getLedgerRecords());
    reportText
}

fn formatSourceLine(sourceLine: &SourceLine) -> String {
    let mut lineText = format!(
        "{:<32} {:>8} {:>9} {:>8}  {}\n",
        sourceLine.getLegacyTable(), sourceLine.getReadRows(), sourceLine.getImportedRows(),
        sourceLine.getSkippedRows(), sourceLine.getTargetTable()
    );
    for (skipReason, skipCount) in sourceLine.getSkipReasons() {
        let _ = writeln!(lineText, "{:<32} {:>8}   skipped: {skipReason}", "", skipCount);
    }
    lineText
}

fn formatTargetCheck(targetCheck: &TargetCheck) -> String {
    let checkText = describeCheck(targetCheck);
    format!("{:<24} {:>8} {:>8}  {checkText}\n", targetCheck.getTargetTable(), targetCheck.getWrittenRows(), targetCheck.getFoundRows())
}

fn describeCheck(targetCheck: &TargetCheck) -> &'static str {
    match targetCheck.isMatching() {
        true => CHECK_PASSED,
        false => CHECK_FAILED,
    }
}

const DATABASE_FAILURE: &str = "database error";
const STORAGE_FAILURE: &str = "file or connection error";

/// A failure without row values: PostgreSQL's code, table and constraint
/// only (its message can quote the offending value).
pub fn describeDatabaseFailure(failure: &sqlx::Error) -> String {
    match failure {
        sqlx::Error::Database(databaseError) => format!(
            "{DATABASE_FAILURE} {} (table {}, constraint {})",
            databaseError.code().unwrap_or_default(), databaseError.table().unwrap_or("-"), databaseError.constraint().unwrap_or("-")
        ),
        sqlx::Error::Io(ioError) => format!("{STORAGE_FAILURE}: {:?}", ioError.kind()),
        sqlx::Error::ColumnDecode { index, .. } => format!("{DATABASE_FAILURE}: column {index} could not be decoded"),
        otherFailure => format!("{DATABASE_FAILURE}: {otherFailure}"),
    }
}
