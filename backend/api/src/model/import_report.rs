//! What `import-legacy` did: per legacy table how many rows were read,
//! imported and skipped (with reasons), and per v2 table whether the rows
//! written are really there. Only counts: never a row's content.

use std::collections::BTreeMap;

/// One legacy table (or part of one) and where its rows went.
#[derive(Clone, Debug)]
pub struct SourceLine {
    legacyTable: &'static str,
    targetTable: &'static str,
    readRows: usize,
    importedRows: usize,
    skippedRows: BTreeMap<&'static str, usize>,
}

/// A v2 table: rows the import wrote and rows found there afterwards.
#[derive(Clone, Debug)]
pub struct TargetCheck {
    targetTable: &'static str,
    writtenRows: i64,
    foundRows: i64,
}

#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    sourceLines: Vec<SourceLine>,
    targetChecks: Vec<TargetCheck>,
    ledgerRecords: usize,
    committed: bool,
}

impl SourceLine {
    pub fn new(legacyTable: &'static str, targetTable: &'static str) -> Self {
        Self { legacyTable, targetTable, readRows: 0, importedRows: 0, skippedRows: BTreeMap::new() }
    }

    pub fn countImported(&mut self) {
        self.readRows += 1;
        self.importedRows += 1;
    }

    pub fn countSkipped(&mut self, skipReason: &'static str) {
        self.readRows += 1;
        *self.skippedRows.entry(skipReason).or_default() += 1;
    }

    /// A row already counted as imported turned out to be replaced.
    pub fn reclassifyAsSkipped(&mut self, skipReason: &'static str) {
        self.importedRows -= 1;
        *self.skippedRows.entry(skipReason).or_default() += 1;
    }

    pub fn getLegacyTable(&self) -> &'static str {
        self.legacyTable
    }

    pub fn getTargetTable(&self) -> &'static str {
        self.targetTable
    }

    pub fn getReadRows(&self) -> usize {
        self.readRows
    }

    pub fn getImportedRows(&self) -> usize {
        self.importedRows
    }

    pub fn getSkippedRows(&self) -> usize {
        self.skippedRows.values().sum()
    }

    pub fn getSkipReasons(&self) -> &BTreeMap<&'static str, usize> {
        &self.skippedRows
    }

    pub fn isBalanced(&self) -> bool {
        self.readRows == self.importedRows + self.getSkippedRows()
    }
}

impl TargetCheck {
    pub fn new(targetTable: &'static str, writtenRows: i64, foundRows: i64) -> Self {
        Self { targetTable, writtenRows, foundRows }
    }

    pub fn getTargetTable(&self) -> &'static str {
        self.targetTable
    }

    pub fn getWrittenRows(&self) -> i64 {
        self.writtenRows
    }

    pub fn getFoundRows(&self) -> i64 {
        self.foundRows
    }

    pub fn isMatching(&self) -> bool {
        self.writtenRows == self.foundRows
    }
}

impl ImportReport {
    pub fn appendSourceLine(&mut self, sourceLine: SourceLine) {
        self.sourceLines.push(sourceLine);
    }

    pub fn appendTargetCheck(&mut self, targetCheck: TargetCheck) {
        self.targetChecks.push(targetCheck);
    }

    pub fn recordLedgerRecords(&mut self, ledgerRecords: usize) {
        self.ledgerRecords = ledgerRecords;
    }

    pub fn markCommitted(&mut self) {
        self.committed = true;
    }

    pub fn getSourceLines(&self) -> &[SourceLine] {
        &self.sourceLines
    }

    pub fn getTargetChecks(&self) -> &[TargetCheck] {
        &self.targetChecks
    }

    pub fn getLedgerRecords(&self) -> usize {
        self.ledgerRecords
    }

    pub fn isCommitted(&self) -> bool {
        self.committed
    }

    /// Every legacy row is accounted for and every v2 count matches.
    pub fn isConsistent(&self) -> bool {
        self.sourceLines.iter().all(SourceLine::isBalanced) && self.targetChecks.iter().all(TargetCheck::isMatching)
    }

    /// The source line for a legacy table, by name.
    pub fn findSourceLine(&self, legacyTable: &str) -> Option<&SourceLine> {
        self.sourceLines.iter().find(|sourceLine| sourceLine.legacyTable == legacyTable)
    }
}
