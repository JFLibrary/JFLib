# Changelog of jflib-diagram-io

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

### Added

- (JD47) Stencil category `outdoor` (`stencil::CATEGORIES`): JFDiagrammer's outdoor stencils of the building plan (vehicles, plants, garden accessories, parking and roads, sports fields, public spaces, irrigation), the submenu Pläne und Grundrisse › Außenanlagen
- (JD44) Stencil category `services` (`stencil::CATEGORIES`): JFDiagrammer's building services stencils (ducts, air terminals, HVAC equipment and controls, pipes and valves, sanitary objects), the submenu Pläne und Grundrisse › Haustechnik
- (JD45) Stencil category `building` (`stencil::CATEGORIES`): JFDiagrammer's building, security and factory stencils, the submenu Pläne und Grundrisse › Gebäude und Sicherheit
- (JD46) Stencil category `furnishing` (`stencil::CATEGORIES`): JFDiagrammer's furnishing stencils of the building plan (interior, office equipment and accessories, appliances, cabinets, workspaces, bath and kitchen), the submenu Pläne und Grundrisse › Einrichtung
- (JD49) Stencil category `orgstyles` (`stencil::CATEGORIES`): the eleven organization chart styles of JFDiagrammer, the submenu Geschäft › Organigramm
- (JD49) `template`: a starter diagram may name its own `stencils` (the windows part of its form; the starters of the organization chart styles open their style's stencil)
- (JD48) Stencil category `directions` (`stencil::CATEGORIES`): JFDiagrammer's map stencils (recreation, landmarks, metro, roads, transportation, directional map 3-D), the submenu Pläne und Grundrisse › Karte
- (JD41) Stencil category `mechanical` (`stencil::CATEGORIES`): JFDiagrammer's mechanical engineering stencils (fluid power, standard parts, tolerances, welding symbols), the submenu Konstruktion › Maschinenbau
- (JD39) Stencil categories `wireframe` and `website` (`stencil::CATEGORIES`): JFDiagrammer's wireframe and website stencils, submenus of Software und Datenbank
- (JD35) The stencil category `electrical` (`stencil::CATEGORIES`): JFDiagrammer's electrical stencils, a submenu of Konstruktion
- (JD32) Stencil sources for foreign icons: `svg:` in a part's header (the part drawn from an SVG, a group of one subshape per format), `notice:` in stencil.txt (`stencil::Built::notice` and the document property Kommentare, `dc:description`), `stencil::Built::names` (the title in five languages), the category `aws` (JFDiagrammer's AWS architecture stencils). The SVG import takes `defs` and `clip-path` naming a clipPath of one rectangle that clips nothing (an editor's export), checked against the curves' true extent; a clip that would cut something off stays an error. The theme locks a shape sets (`LockThemeColors`, `LockThemeEffects` ... `LockVariation`) and its `ShdwPattern` also go onto the subshapes of its SVG drawing
- (JD28) Template starters: shape data and User cells of a shape (`Prop.<Row>`, in five languages too, `User.<Row>`) and `layout: orgchart` (the charts laid out under their roots); the context register `orgchart` (`template::REGISTERS`); stencil fields with `Unit = date` and a fixed clock while a stencil builds (`stencil::BUILD_CLOCK`)
- (JD28) Stencil master texts with run marks `{cp N}` (`diagram_core::field::marked`): the tool refuses a mark without its [Character] row, with file and line; a further [Character] row gets every cell it does not name (Visio 16 reads a missing one as 0, FontScale too, not as the style's); it refuses field marks that do not count 0, 1, 2 ... in the text (Visio 16 counts them and does not read their number)
- (JD20) `comments`: the comments part `/visio/comments.xml` (`application/vnd.ms-visio.comments+xml`, named by the main part with …/visio/2010/relationships/comments) is read into `Document::comments` and written back from it as Visio 16 writes it (ShowCommentTags, AuthorList, CommentList; a file Visio saved again holds our entries unchanged, the check of 2026-12-02); a part that is not understood stays bytes as before, `comments::editable(&doc)` then says no. Bounded and without recursion as every reader
- (JD22) `header_footer`: the HeaderFooter element (headers and footers of printed sheets) read and written typed, unknown parts kept; `expand` fills in Visio's escape codes. Stencil sources: `[Field] Unit = date`; `NOW()` is computed with a fixed date while a stencil is built, so that builds stay the same
- (JD31) Template starters: a shape's control handles (`Controls.<Row>.X`, `Controls.<Row>.Y`); walls, doors and windows of a starter are joined and docked as when they are dropped (`diagram_core::plan::docked`)
- (JD34) Template starters: a text keeps the marks of master texts ({cp N} starts the run of Character row N, {fld N} a field; a mark without its row is a build error); a new drawing from a template compares a shape's text with the master's texts as shown, so texts with marks take the chosen language too. Stencil SVG drawings: a link (`<a>`) is read as a group (its href does not matter)
- (JD34) Template starters: the shape data and User cells of a group's parts (`Sub.<n>.Prop.<Row>`, `Sub.<n>.User.<Row>`, n from 1 in the order of the master's parts; no languages; a part or row the master lacks is a build error with file and line); a connector master between two shapes (Stencil, Master, From, To) takes Actions rows and shape data
- (JD38) `stencil::CATEGORIES` knows `process` (the process engineering stencils, Konstruktion › Verfahrenstechnik in JFDiagrammer)
- (JD38) Stencil sources: `line_pattern: tile | over_line` makes a master a custom line pattern (PatternFlags 81: tiles at their size; 113: over the line itself, as Visio's own PID patterns), for `LinePattern = USE("name")`
- (JD40) ics: iCalendar events read (decode, read: summary, location, start, end, all-day, a time zone offset); template starters with layout: schedule (timelines configured and their markers attached, a year calendar laid out, loose Gantt rows adopted by the chart above them, PERT nodes linked) and the registers gantt and calendar

- (JD37) Stencil sources: `[SvgColors]` (rows `Color = #RRGGBB; Value = <formula or colour>`) writes a colour of the master's `svg:` drawings as that value wherever they fill or stroke in it, `Sheet.1!` being the master shape (also in included files; without `svg:` or with a colour twice a build error). Template starters: `Controls.<Row>.On = "row"` and `Controls.<Row>.Point = n` glue a control handle of the shape to connection point n (from 1) of the shape of an earlier row, as the app glues a dragged handle (`LOC(PNT(...))`)
- (JD42) Stencil category `sw` (`stencil::CATEGORIES`): JFDiagrammer's software stencils, the submenu Software und Datenbank › Software
- (JD50) `stencil::finish_master`, `MasterProps` / `set_master_props`, `master_icon`, `icon_decode` / `icon_encode`, `icon_of` / `set_icon`, `random_guid`, `PF_*`: masters the user makes or changes written the way the stencil tool writes its masters (Visio's attributes, a kept BaseID and a new UniqueID, the JFD_ cells in five languages, the rendered 32 x 32 icon); `master_icon` renders on an empty page of its own when the first page has shapes
- (JD51) Template registers bound to the drawing: `template::REGISTERS` knows `plan` (the register Plan of building plans), `space_plan` (its space plan form) and `process` (Verfahrenstechnik); `template::visio_registers` reads the register a drawing Visio made from one of its templates asks for from the add-on events of its EventList (Aec, FMModel, PESolution, GC, ts; measured in Visio 16)
- (JD52) Stencil sources: layer: and shape_categories: in stencil.txt (every master) and in a master's header (- for none); the master page gets a Layer row per layer with the names in five languages (stencil::LAYERS, User.JFD_Layer<n>), every shape of the master LayerMember, the master shape User.msvShapeCategories
- (JD52) stencil::LAYERS: the German names as the German Visio's stencils have them (Visio merges layers by name)
- (JD52) Stencil sources: TxtAngle alone counts as part of a text block (the tool writes the rest; Visio read the missing cells as 0)
- (JD52) Stencil sources: layers.txt beside stencil.txt (layer: and shape_categories: for every master, sections [stem, stem_*] for the masters whose file stem matches, the first that matches counting; a section matching no master, a key in both files or a layer over a master's own header are build errors), so that generators rewriting stencil.txt and the masters leave it alone; stencil::LAYERS with Beam, Opening Element, Grid Line, Grid Origin, Printer, Humans, Built in Accessory, Table Inheritance, Type Inheritance, Composite Types (Visio 16's NameU)

### Changed

- The readers of .vsdx and .vdx give the field marks of a text the Field rows Visio 16 shows for them (`diagram_core::field::count_marks`): files whose marks are out of order show what Visio shows; those of Visio are in order already
- (JD33) Stencil sources: a 1-D master may have parts (`[Part NAME]`): Visio's own timelines are 1-D groups
- (JD52) A stencil part's field and run marks are checked against the part's own [Field] and [Character] rows (a mark without its row is a build error, as on the master shape)

### Fixed

- (JD22) Dates in cells with U="DATE" are read and written as Visio has them ("2026-12-02T20:19:56", `field::iso_date`, `field::date_iso`); a number there was 30 December 1899 to Visio, in text fields and in shape data
- (after JD22, Visio check) The style Text Only of new documents sets its text at the top left without margins, which Visio 16 fills in for the style with the ID 1; the text was centred here and left in Visio. Files written before keep their styles
- The reader of binary stencils writes DT and DA in formulas in internal units, as Visio does when it saves the stencil as .vssx (`GUARD(2DT)`, `GUARD(1DA)`); they were in points and degrees, which Visio read wrongly from a stencil saved as .vssx, and an angle in DA was recalculated 57 times too large
- A formula's text in a cell that holds numbers, as an older version wrote it (`LineWeight V='1pt' U='PT' F='Inh'`, which Visio 16 draws an inch thick), reads as the number (`formula::heal`) and is written as such

## [0.2.2] - 2026-12-02

### Added

- The crate, for Visio's file formats (the VSDX family) and diagram exports; the plan is
  [apps/JFDiagrammer/PLAN.md](https://github.com/JFLibrary/JFLib/blob/main/apps/JFDiagrammer/PLAN.md).
- Reading the VSDX family (stage JD3): `vsdx::read(bytes, &Limits)` takes `.vsdx`, `.vsdm`,
  `.vstx`, `.vstm`, `.vssx` and `.vssm` (`Format`, by the main part's content type or the
  extension) into a `diagram_core::Document`:
  - DocumentSettings, colours, fonts, styles and the document sheet; pages and masters with
    their sheets, shapes (groups, foreign objects, deleted subshapes), texts with their marks and
    `Connect` entries; master icons; themes kept raw
  - `windows.xml`, properties, pictures, comments, data recordsets, solutions and unknown parts
    as `Document::parts`, every relationship in `Document::rels`
  - unknown attributes, elements and text in the `Extras` where they stood; nothing recomputed
    or rerouted
  - the macro project of a macro-enabled file is kept and never run; one in a file that may not
    carry macros is `Error::Macros`
  - every file is untrusted: `Limits::VSDX` bounds the ZIP container (100000 parts, 512 MiB a
    part, 2 GiB in all, no part denser than 200:1), XML nesting, attributes and namespace
    declarations, shapes, cells, rows, sections, pages/masters/styles and every other item kept,
    formula and text length; an XML reader of its own without recursion (mixed content, no
    DOCTYPE, no entities); cycles of styles, masters and background pages are `Error::Cycle`;
    references that name nothing are kept and reported (`Warning`)
- Writing the VSDX family (stage JD5): `vsdx::write(&doc, &WriteOptions)` writes a
  `diagram_core::Document` as any of the six files (`WriteOptions::format`: a drawing as a
  template and so on, EX-11; the DEFLATE level; the ZIP bounds, `Limits::VSDX.zip` by default):
  - document.xml, pages.xml, masters.xml and their parts, the themes and every part kept as
    bytes (unknown packages pass through)
  - the unknown attributes, elements and text of every element at their place; every
    relationship with its id (new ones `rIdN`, the main part's of Visio's own type); deleted
    subshapes with ID 4294967295; children in [MS-VSDX]'s order; numbers in the shortest form
    that reads back the same
  - deterministic: a file read and written unchanged reads back as the same model and writes
    the same bytes again
  - a document without `windows.xml` gets one of its own: desktop Visio refuses a file without
    it (error 271), although [MS-VSDX] calls the part unused
  - the macro project of a `.vsdm`, `.vstm` or `.vssm` goes back unchanged and is never run;
    into a format without macros it is `WriteError::Macros`
  - no recursion, no panic: a part kept as bytes without a valid name or content type is
    `WriteError::Part`, raw XML from the model that is not well-formed where it stands
    `WriteError::Xml`
- New documents of JFLib's own (decision V3): `vsdx::new_document(kind, Measure::Metric |
  Measure::Us)` makes a drawing, template or stencil with own styles (No Style, Normal,
  Connector, Guide, Text Only in NetLab colours and Inter), the document sheet, the 24 colour
  indexes [MS-VSDX] fixes, one page (A4 or Letter landscape; a stencil's without contents), an
  empty `windows.xml` and the own DrawingML theme "NetLab" from the NetLab style's palette;
  nothing comes from Visio's files
- The stencil build tool (stage JD9): `stencil::build(&files, Measure)` compiles the text
  sources of a stencil (a `stencil.txt`, one `.master` file per master, optional SVG drawings;
  the format is apps/JFDiagrammer/stencils/README.md) into a stencil document,
  `stencil::build_vssx` also into `.vssx` bytes; `Built { doc, stencil, file, category,
  measure }`, `Built::vssx_name`, `SourceError { file, line, message }`, `CATEGORIES`:
  - header lines, ShapeSheet sections, rows with continuation lines, `;`-separated cells,
    language suffixes (`.de` `.en` `.es` `.it` `.fr`, all five or an error) and measure
    suffixes (`.metric`, `.us`); section, row and cell names checked against what each section
    holds
  - constants as values with their unit, everything else as formulas whose values the formula
    engine of jflib-diagram-core computes; an unknown function, a reference into nothing, an
    error value or a cycle is an error naming the source line
  - the Master attributes Visio writes (Name and Prompt in the build language, IsCustomName(U),
    IconSize, AlignName, MatchByName, IconUpdate, PatternFlags, Hidden, MasterType),
    name-based BaseID and UniqueID (SHA-1, RFC 4122 version 5; the UniqueID follows the
    content), the master page sized to the shape at 1:1, `ShapeKeywords`, and JFDiagrammer's
    JFD_ User cells with the names, QuickInfos, keywords, texts and translated cells in five
    languages (`diagram_core::instance` reads them)
  - icons rendered from the shapes themselves: 32x32 ICO with 16 colours and a mask, the kind
    Visio writes
  - SVG drawings as Geometry: path (M L H V C S Q T A Z), rect, circle, ellipse, line,
    polyline, polygon, g, transforms; lines as `LineTo`, curves as exact cubic `NURBSTo` rows,
    arcs in pieces of at most 90 degrees; one format on the master shape, several as a group
    of full-size subshapes
  - the same sources give the same bytes; no panic, bounded counts, no recursion
- (JD10) The stencil build tool takes `hidden: true` in a master's header (the master's `Hidden="1"`: in the file, not in the Shapes panel; JFDiagrammer's flowchart frame and lists)
- (JD13) The stencil build tool builds 1-D masters: a master whose `[Shape]` sets `BeginX`, `BeginY`, `EndX`, `EndY` (lengths from 0) gets Visio's 1-D formulas where it writes none (`PinX = GUARD((BeginX+EndX)/2)`, `Width = GUARD(SQRT(...))`, `Angle = GUARD(ATAN2(...))`, `LocPin = GUARD(...)`), its master page is `BeginX+EndX` by `BeginY+EndY`, `Height` may be 0 or a formula; 2-D masters are written as before
- (JD13) `stencil::file_name` / `parse_file_name` and `FILE_PREFIX`: JFDiagrammer's own stencils are named `jfd_<stem>_m.vssx` / `_u.vssx` (`Built::vssx_name`, the stencil windows of templates), so that Visio never opens one of its own stencils of the same name (ARROWS_M.VSSX) for ours and Visio's names are never taken for ours
- (JD13) The template build tool `template` (apps/JFDiagrammer/templates/README.md): `build(&files, Measure, &stencils)` and `build_vstx` compile `template.txt`, `*.starter` and `rules.txt` into the forms of a template (`BuiltTemplate`: the blank one and one per starter diagram) and `.vstx` bytes, with the stencil windows in `windows.xml` as Visio writes them, the rule set in `visio/validation.xml` and the catalogue's JFD_ cells; `stencil_windows`, `set_stencil_windows`, `info`, `registers` and `to_drawing` for templates at run time; unit tests in the crate (`cargo test -p jflib-diagram-io --lib`)
- (JD15) Text fields in the stencil build tool: a master's `[Field]` section (`Value`, `Format`, `Type` ...; the tool's own key `Unit` gives `Value` the unit the field shows, `Unit = mm`) and `{fld N}` marks in its text (`diagram_core::field::marked`); a mark without its row is a build error. The rack stencil's dimensions use it
- Stencil sources (stage JD13): the master keys `include:` (sections shared by many masters from .inc files, merged under the master's own cells, errors name the included file), `scale: 1:N` (a master page drawn to scale, line weights on paper) and `size:` (the size of a master whose Width or Height is a formula); apps/JFDiagrammer/stencils/README.md
- Reading Visio's XML formats of 2003-2010 (stage JD16 of apps/JFDiagrammer/PLAN.md): `vdx::read(bytes, kind, &Limits)` takes .vdx (drawing), .vsx (stencil) and .vtx (template), DatadiagramML after Microsoft's public schema reference, into the same `diagram_core::Document` the VSDX reader fills, so that `vsdx::write` saves it as .vsdx, .vssx or .vstx: cells with formula, value, unit and error (nothing computed), single-row sections flattened, Char/Para/Prop/Act/SmartTagDef as Character/Paragraph/Property/Actions/ActionTag rows (named by NameU, Name or Row_<ID>), Geom as Geometry sections, FaceName IDs of the font cells as font names, base64 pictures as parts (PNG, JPEG, GIF, TIFF, BMP, EMF, WMF; a bitmap without file header gets one), masters with icons, pages, connects, DocumentProperties as docProps, Windows as windows.xml, EventList and HeaderFooter, VBProjectData as vbaProject.bin (a .vsdm, never run); tab stops, solution XML, data connections and other namespaces left out (`Warning::LeftOut`). Bounded like a VSDX file by `vsdx::Limits` (the file's size by `zip.part_bytes`), no recursion; `vdx::kind_of`, `vdx::sniff`
- Document properties and the window state (stage JD16, DF-09, DF-10): `props::read(&doc)` / `props::write(&mut doc, &Props)` read and write docProps core.xml, app.xml and custom.xml (title, subject, author, keywords, comments, category, language, dates, template, company, manager, hyperlink base, custom properties; a part is only touched when one of its entries changed, app.xml keeps everything else); `windows::drawing_window` / `set_drawing_window` the drawing window of windows.xml (page, zoom, centre, rulers, grid, guides, page breaks; the other windows stay as written); `vsdx::remove_macros` takes a macro project out (for saving as .vsdx after the user's yes), and the writer hangs a vbaProject part without relationship on the main part
- (JD26) Stencil sources: group masters of parts. `[Part NAME]` in a master file starts a subshape with its own header lines (`text.<lang>` in five languages, `style`, `line_style`, `fill_style`, `text_style`) and sections; `Sheet.1!` names the master shape and `Sheet.2!` ... the parts in every formula of the master and is written as the shapes' IDs; a part without its own transform is as large as the group (`GUARD(Sheet.1!Width)` ...); its five texts go into `User.JFD_Text` of its sheet in the master. Parts next to `svg:`, on a 1-D master, with language-suffixed cells, and a `Sheet.N!` that is not there are refused with file and line
- (JD26) Template starters place 1-D masters by their ends (`BeginX`, `BeginY`, `EndX`, `EndY`) and glue an end to a connection point of a shape in an earlier row (`BeginOn`/`BeginPoint`, `EndOn`/`EndPoint`, the point from 1) through `glue::glue`; `template::to_drawing` gives the parts of group masters the text of the chosen language (`instance::localize_parts`)
- (JD17, DF-30) vss::read(bytes, DocKind::Stencil, &Limits) imports the binary formats of Visio 2003-2010 (version 11; .vss, also .vsd/.vst as far as their masters and styles go) into the model, import only: the compound file (archive::cfb), the VisioDocument stream's tree of streams with LZSS, chunks, and from them colours, fonts, styles (with Visio's four unnamed ones), the document sheet and masters with BaseID, prompt, page sheet and shapes: cells with formula and value (XForm, 1-D, text transform, line, fill, text block, character, paragraph, protection, misc, group, events, help, layer membership, geometry rows, connection points, controls, user cells, shape data, actions, fields, scratch), formulas turned back into Visio's text (operators, IF/AND/OR, about 50 functions, references by name), texts with their runs and fields; the result goes through the XML of 2003-2010 into vdx::read, so both formats share every rule of the model; vss::to_vdx gives that XML, vss::sniff and vss::kind_of. Bounded like VSDX (file, streams, all streams, nesting, each stream used once, chunks, the XML); vsdx::Error::Binary for a broken binary structure, version 6 named as such; what is not converted is a Warning::LeftOut
- `data`: Visio's external data parts (stage JD18, DF-12): `connections.xml`, `recordsets.xml` and each recordset's ADO data part are read into `Document::data` and written back with Visio's names, content types and relationships (parts that are not understood stay bytes, as before); `data::ado` gives a recordset's rows as an ADO persisted recordset, with Visio's row ID column `_Visio_RowID_` first; checked against Visio 16: its own data parts (`_Visio_RowID_`, LangID `de-DE`, names without `rs:name`) read, and a drawing Visio saved without loading its rows (every key value the first row's) keeps its row IDs by their order and gets its key values back; without the row ID column Visio 16 never returns from `GetDataRowIDs` and "Daten aktualisieren" fails with "???" (hand check 2026-11-29), which is why it is always written
- `textdraw`: a connected drawing from a text file (stage JD18, IM-08): `parse(text, &Options, &Limits)` reads Shape and Link records (comma, tab or semicolon, `sep=`, quoted fields over several lines, comment lines and field headings, units) into a `Plan` with the problems of each line, `layout` arranges shapes without a position in layers, `apply` builds instances of the chosen masters (else rectangles) with text, size and shape data and glues the links as dynamic connectors; bounded as untrusted input, no recursion
- (JD19) `report`: shape report definitions as Visio keeps them. `parse` and `to_xml` read and write the VisioReportDefinition XML, the same text as a `.vrd` file; reading is bounded and takes no DTD, unknown attributes and elements are kept. The definitions in the document sheet's `User.visPropRptN` rows are transactions (`stored`, `find`, `add`, `replace`, `rename`, `remove`)
- (JD29) jflib-diagram-io: stencil masters with `line_end: true` (a custom line end, PatternFlags 1026) and `\n` line breaks in texts; template starters with `List` (a row of a list), `In` (a member of a container) and a connector master between two shapes (`Stencil`/`Master` with `From`/`To`)

- (JD27) Template starters run Actions rows of a master after the drop (`Actions = "Type1;Trig2"`, in order, as clicks in the context menu through `Engine::run_action`): a starter chooses the type of a shape; a row the master does not have is refused with file and line

### Changed

- (JD19, Visio check) `report`: "exists" and "does not exist" are written as Visio's own definitions write them, Condition 8 with the Boolean Value 1 or 0 (an earlier 7 reads as "does not exist"); new definitions are written with `AdvancedFilter="0"`, with which Visio applies the criteria
- (JD11) New documents are themed: a style "Theme" (ID 5) with THEMEVAL() cells, "Normal" based on it, "Connector" on the connector scheme's style 1, "Text Only" with the dark font style 1 and Visio's text contrast rule; the page shows the design NetLab, variant 1 (its theme part now carries Visio's extensions); the root style holds the NetLab look without a design
- The stencil tool's SVG import keeps the document's order as JFNetworker's tools/vsym.py does: consecutive elements of one format share a subshape, a format that comes back later is a subshape of its own (before, every format was one layer where it first appeared and later parts vanished under the body); overlapping filled parts of one format get subshapes of their own (no holes from the even-odd rule); sub-paths of one kind share a Geometry section; an SVG group gets SelectMode 0; SVG masters get new UniqueIDs
- The VSDX parts are read with jflib-formats' strict `formats::xml::Reader` instead of a reader of the crate's own (namespaces, positions and `skip` came along from it; the rules are the same). Every file diagramiotest writes is the same as before.

- (JD27) The subshapes the stencil tool makes from an SVG drawing take the style Normal, whatever styles the master's head names: a line style Connector for the text under a symbol gave their open paths the design's arrowheads

### Fixed

- (JD27 Visio check) The stencil tool gives every filled figure of an SVG drawing a Geometry section of its own (unfilled ones of the same format still share one): Visio fills the figures of one section as a single figure whose later MoveTo rows are joined by lines (its SVG export says L, not M), so a calculator's keys came out as a zigzag and racks were bridged by grey wedges; the network symbols of JD13 had the same faults in Visio
- (JD19, Visio check) A `Cell` without `V` whose only content is text takes that text as its value: Visio 16 writes long strings with line breaks so (the report definitions of `User.visPropRptN`); before, the text went into the extras and the value stayed empty
- The stencil tool rendered each master's icon after a recalculation of the whole stencil: a stencil of 150 masters took minutes; the icon instance now inherits the values computed for the master
- (JD13) Rows of a shape's Geometry and Connection sections are written with their type `T`, as Visio writes them: a row that overrides an inherited one (a resized instance of a master) gets the inherited row's type, a Connection row without one `T='Connection'`. Without it Office's previewer (`VPREVIEW.EXE`, the preview pane of Windows Explorer) hung, and Explorer with it, and desktop Visio passed over the rows and drew such shapes with the master's geometry
- (JD26 Visio check) The stencil tool writes a text block whole: a master or part that sets some of `TxtPinX`, `TxtPinY`, `TxtWidth`, `TxtHeight`, `TxtLocPinX`, `TxtLocPinY` gets the others as the shape's box. Visio reads a missing one of them as 0: the top level of the layered pyramid (`TxtPinY` alone) showed its text 0 wide at its left edge, the labels of the free-standing rack devices sat half a width to the right
- (JD26 Visio check) The style Connector of new documents draws its line in the variant's colour 7 (`QuickStyleLineColor 106`): NetLab's connector line is dk2 (slate), and Visio 16 takes only dk1, lt1, the accents and the placeholder from a theme's style lists -- dk2 (also written as a fixed colour, or as dk1 with transforms) it draws in the shape's quick style colour. Colour 7 is that slate in NetLab's variants 1 .. 3, so Visio now shows NetLab's connectors slate there as JFDiagrammer does (variant 4: grey); JFDiagrammer reads dk2 as before
- (JD26 Visio check) New documents number their styles as Visio does: 0 No Style, 1 Text Only, 2 None (new: no line, no fill), 3 Normal, 4 Guide, 6 Theme, 7 Connector; DocumentSettings name Normal (3) and Guide (4). Visio 16 names the styles 1, 2 and 3 of a file Text Only, None and Normal whatever they are called, so it showed our Normal as Text Only, Connector as None and Guide as Normal, and its connector tool drew in a drawing of ours with a Connector of its own based on that guide (0 pt, light blue, dashed); now it keeps every name and its connector tool takes our Connector. Files written before keep their IDs; masters still find the drawing's styles by name
- VSS: a formula block whose length wraps on 32-bit targets ends its row instead of panicking or looping
- (JD21) The stencil build tool wrote a control point's `Tip` as a cell named Tip; VSDX names it `Prompt` (as Visio's files do), which is what Visio and JFDiagrammer read as the tip (the translated texts are `Control.Row_k.Prompt` now)
- Binary stencils (.vss): a formula links the pieces of its values instead of copying the text for each operator (a value in 200000 parentheses took 33 s, now 28 ms) and is left out past Limits::formula_bytes; a text counts its fields as it goes and walks its character, paragraph and tab runs with a cursor (a million fields: past 90 s, now 0.6 s) and is bounded by Limits::text_bytes; streams whose pointers overlap are refused (300 pointers into one stream of 1 MB read 300 MB).
- Binary stencils (.vss): the rows of a section, the strings of an object, the Geometry order, the row names, the styles' and masters' name indices, the masters and the shapes of a master with their children are looked up in maps instead of searched (200000 rows of a section: past 90 s, now 0.1 s); the size limit is checked before a value is escaped (a character becomes up to six bytes), as in the XML formats (.vdx) for the text of an element.
- Data parts of VSDX files: connection and recordset IDs, columns, the attributes of a recordset's schema, the key values by row, the relationships and parts by name are looked up in maps (100000 connections took 42 s, now 0.14 s; 16000 columns of 20 rows 13.5 s, now 0.35 s); writing puts the new parts and relationships in at once and finds free part names in a set; a prefixed foreign attribute (mc:Ignorable) keeps the declaration of its prefix, which was dropped (the written part had an unbound prefix). Writing a package names new pages and masters from where the last free number was, not from 1 for each (O(P^2)).

### Security

- An XML part with `<?>` (a processing instruction without a target) made the reader panic, which ends an app built with panic = abort; it is a syntax error now.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.2
