# Changelog of jflib-sheet-io

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.2] - 2026-12-02

First release on crates.io.

### Added

- Spreadsheet import for JFDiagrammer's data linking (JD18; FEATURES.md IM-05, IM-10, decision F6). `xlsx::Workbook` reads Office Open XML workbooks (.xlsx, .xlsm without running or reading the macros, .xltx, .xltm; transitional and strict): the workbook part through the package's officeDocument relationship and the sheets through the workbook's relationships, sheets with state and kind (worksheet, chartsheet, other), defined names global and sheet-local with their area when they are one rectangle (built-in `_xlnm.*` names marked), the tables (ListObjects) of the worksheets as names, the 1900 and 1904 date systems. `sheet` gives one worksheet as a sparse `Grid` of the stored values (a formula's cached result; formulas are never evaluated): shared strings with rich runs, phonetic runs left out, `xml:space`, `_xHHHH_` escapes, inline strings, numbers, booleans, errors, ISO dates, dates and times by built-in and custom number formats (`[h]:mm` as elapsed time), rows and cells without positions or out of order (a cell given twice: the last wins). `table` / `sheet_table` give a rectangle or the used range as a `Table` with column names (trimmed, `F<n>` for empty ones, numbered duplicates). `csv::read` reads RFC 4180 and what Excel writes (quoted delimiters and line breaks, CR LF / LF / CR, `sep=`, lenient quotes), detects the encoding (BOM, UTF-16, UTF-8, else Windows-1252) and the delimiter (TAB, `;`, `,`, `|`); `csv::to_table` types numbers (German ones with `;`), booleans (TRUE/FALSE/WAHR/FALSCH) and dates (ISO, d.m.yyyy). Common types `Value` (dates as OLE Automation dates), `CellError`, `CellRef`, `Area`, `Table`, `parse_ref`, `parse_area`, `col_name`, `quote_sheet`, `civil`, `serial`. Files are untrusted input: `xlsx::Limits` (ZIP limits with the compression ratio checked before inflating, rows, columns, cells, shared strings and their bytes, text per sheet, XML nesting) and `csv::CsvLimits` (bytes, records, fields, field bytes); no DTD, no entity expansion, no allocation sized by what a file advertises, sparse cells, no recursion. apps/codectest --sheet checks hostile workbooks and texts.
- Spreadsheet export for JFDiagrammer's shape reports and data export (JD19; FEATURES.md EX-12, EX-16). `xlsx::write(&BookOut, &WriteOptions)` writes typed rows as an Office Open XML workbook Excel opens without repair: sheets in tab order (`SheetOut::new`, `SheetOut::from_table`), header rows bold and kept in view by a frozen pane, column widths given or estimated from the content, a filter on the header (with Excel's hidden `_xlnm._FilterDatabase` name); texts as shared strings with Excel's `_xHHHH_` escapes (control characters and CR; `_x005F_` before what would read as an escape) and white space at the ends kept, numbers as the shortest text that reads back (NaN and infinities as `#NUM!`), booleans, the seven errors of ECMA-376 (the newer ones as their text), dates as serials of the 1900 date system with the number formats Excel picks itself (short date, short date and time, time), a date Excel cannot show as its text; formulas never. Excel's limits are errors (`xlsx::WriteError`), not files Excel repairs: rows, columns, 32 767 characters a cell (`MAX_TEXT`), sheet names (`MAX_SHEET_NAME`, `[ ] : * ? / \`, control characters, `'` at an end, "History", duplicates in any case), widths; `WriteOptions` sets the DEFLATE level and bounds the cells and the bytes of XML, cell by cell. Deterministic: no time stamps, the same rows give the same bytes. `csv::write` / `csv::write_table` with `csv::WriteOptions`: delimiter (`,` `;` TAB `|`), CR LF or LF, UTF-8 with or without BOM, UTF-16, Windows-1252 (a character it lacks is `WriteError::Unmappable`, never a silent `?`), a decimal comma (`WriteOptions::GERMAN`), ISO dates, TRUE / FALSE, RFC 4180 quoting (also white space at an end and a first field `sep=`), `guard_formulas` against formula injection (off by default: it changes the data, the application decides), `max_bytes`. `csv::to_table` reads German numbers with an exponent (`1,5e-07`) too. What is written reads back through `xlsx::Workbook` and `csv::read` as it was written (unit tests); apps/codectest --sheet writes and reads back 400000 cells and 200000 records.

### Fixed

- csv::to_table takes a count of values (rows times the width, the padding included) and gives Limit("cells") past it: one record of 16384 fields over 100000 short ones passed every CsvLimits and padded them to 1.6 billion values (52 GB); the columns past the header that hold nothing are found once per record, not once per column and record.
- xlsx::Limits::sheets and ::names bound the sheets and the defined names with the tables of a workbook (10000 and 100000 by default); each name finds its sheet in a map, not by lowering every sheet name (10000 sheets with 100000 names: 10^9 strings), and a worksheet or table part several sheets share is read once (10000 sheets on one worksheet naming one table 29000 times: 290 million names, past 50 GB).

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
