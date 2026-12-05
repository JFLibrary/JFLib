# Files of another writer (U25)

Seeds of `fuzz_checks` (jfWord `--self-test`, `--self-test-fuzz`). LibreOffice 26.2 wrote them
headless on 2026-12-05 from a synthetic page written for the purpose (headings, bold, italic,
underlined, struck-through, coloured and sized text, super- and subscript, special characters
in German, Greek, CJK and Hebrew, nested lists, a table with merged cells, alignment, indents, a
link, a tab). No other content and no metadata (author and creator are empty). See also
`apps/codectest/fixtures/lo`.

The page is `source.html`; LibreOffice's own HTML takes the name `probe.html` in the last step,
so the source is copied under that name first and the copy is overwritten at the end.

    cp source.html probe.html
    soffice --headless --convert-to "html:XHTML Writer File:UTF8" probe.html -> probe.xhtml
    soffice --headless --convert-to odt probe.html                           -> probe.odt
    soffice --headless --convert-to "docx:MS Word 2007 XML" probe.odt        -> probe.docx
    soffice --headless --convert-to "rtf:Rich Text Format" probe.odt         -> probe.rtf
    soffice --headless --convert-to "html:HTML (StarWriter)" probe.odt       -> probe.html
