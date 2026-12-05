# Files of another writer (U25)

Seeds of the fuzzing groups `codectest --archive --only fuzz` and `--sheet --only xlsx_fuzz`, and
of jfWord's `fuzz_checks` (`apps/jfWord/fixtures/lo`). LibreOffice 26.2 wrote them headless on
2026-12-05 from synthetic text written for the purpose: a page with headings, formatting,
lists, a table with merged cells and special characters (German, Greek, CJK, Hebrew), and a
table of five rows with German numbers, dates, a formula and a field spanning two lines. No
other content and no metadata (author and creator are empty).

The sources are here: `tabelle.csv` (UTF-8, semicolons; also a seed of `--sheet --only
csv_fuzz`) and the page `../../../jfWord/fixtures/lo/source.html`, copied as `probe.html` for
the first command.

    cp ../../../jfWord/fixtures/lo/source.html probe.html
    soffice --headless --convert-to odt probe.html            -> probe.odt
    soffice --headless --convert-to "doc:MS Word 97" probe.odt -> probe.doc   (compound file)
    soffice --headless --infilter=CSV:59,34,76,1 --convert-to "xlsx:Calc MS Excel 2007 XML" tabelle.csv
    soffice --headless --infilter=CSV:59,34,76,1 --convert-to "xls:MS Excel 97" tabelle.csv
    rm probe.html
