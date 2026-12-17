// diagramiotest -- the tests of the diagram codecs (lib/diagram_io), after the pattern of codectest
//
//   diagramiotest --check [--only A,B] [--except C,D]   every group, or those whose names start
//                                         with A or B, without those starting with C or D; exit
//                                         code 1 when a check fails (tests/vsdx*.uis run it, each
//                                         a share of the groups)
//   diagramiotest --corpus DIR            the local load tests with the files in DIR (default: the
//                                         first apps/JFDiagrammer/context/files above the current
//                                         folder; skipped when there is none)
//   diagramiotest --write-samples DIR     write the self-built sample files (.vsdx, .vssx, .vsdm ...)
//                                         to DIR, to open them elsewhere
//   diagramiotest --write-golden DIR      (JD4) the golden images of the viewer tests anew
//   diagramiotest --write-drawings DIR    (JD4) the viewer tests' drawings as .vsdx
//   diagramiotest --write-gegenprobe DIR  (JD7) the glue drawing for the Visio counter-check,
//                                         (JD10) JD10-Gegenprobe-Strukturen.vsdx
//   diagramiotest --growth REPS           the formula engine's times on built drawings of 1000 ..
//                                         16000 shapes (min, median of REPS runs)
//   diagramiotest --render-corpus DIR [--width PX]   (JD4) the local files' pages as PNG and SVG
//   diagramiotest --write-export-golden DIR   (JD12) the export's golden images anew
//   diagramiotest --write-exports DIR [--corpus DIR]   (JD12) the self-built drawings and the local
//                                         files as PDF, SVG and PNG (to compare with Visio)
//   diagramiotest --write-stencils DIR   (JD9) the start set's stencils as .vssx (stencils.rs)
//   diagramiotest --write-design-golden DIR   (JD11) the designs' golden images anew
//   diagramiotest --design-probe DIR     (JD11) the own designs on the sample drawing as PNG, and
//                                         one .vsdx a design for the Visio counter-check (designs.rs)
//   diagramiotest --write-jd22-designs DIR   (JD22) JD22-Designs.vsdx: a mix of designs, an own
//                                         colour set, the embellishment levels, for the Visio
//                                         counter-check (designs_parts.rs)
//   diagramiotest --write-stencil-previews DIR   (JD10) the structure stencils' masters as PNG
//                                         (containers, cff, callouts; stencil_structs.rs), (JD13)
//                                         probeblatt.png: the shape stencils (stencil_shapes.rs),
//                                         <folder>-alle.png: every master of each stencil
//                                         (stencil_overview.rs), (JD26) probeblatt-jd26.png: the
//                                         general and business-graphics stencils
//                                         (stencil_business.rs), (JD27) probeblatt-jd27.png
//   diagramiotest --write-jd29-overview DIR   (JD29) <folder>-alle.png (and -kontrast) of the
//                                         software and database stencils only
//   diagramiotest --write-jd52-gegenprobe DIR   (JD52) the Visio counter-check of the gaps P1/P2 (jd52.rs)
//   diagramiotest --write-overview FOLDERS DIR   (JD52) <folder>-alle.png (and -kontrast) of the
//                                         stencils named (comma-separated folders) only
//   diagramiotest --write-jd29-gegenprobe DIR   (JD29) the software and database stencils, the
//                                         templates uml and database, a drawing from each starter,
//                                         the probe sheet and every master for the Visio counter-check
//   diagramiotest --write-jd29-probe DIR   (JD29) probeblatt-jd29.png and .vsdx: the software
//                                         and database stencils (stencil_software.rs)
//   diagramiotest --write-jd38-overview DIR [--folder F]   (JD38) every master of the process
//                                         stencils, all and in every variant (stencil_pid.rs);
//                                         JFD_SOURCES_DIR=apps/JFDiagrammer reads the tables from disk
//   diagramiotest --write-jd38-gegenprobe DIR   (JD38) the process stencils, the templates pid and
//                                         process_flow, the probe sheet, every master and every variant
//   diagramiotest --write-jd38-probe DIR   (JD38) probeblatt-jd38.png and .vsdx: the process
//                                         engineering stencils and a small P&ID (stencil_pid.rs)
//   diagramiotest --write-jd41-overview DIR [--folder F]   (JD41) every master of the mechanical
//                                         stencils, all and in every variant (stencil_mech.rs)
//   diagramiotest --write-jd41-gegenprobe DIR   (JD41) the mechanical stencils, the templates
//                                         mech_parts and fluid_power, the probe sheet, every master and
//                                         every variant for the Visio counter-check
//   diagramiotest --write-jd41-probe DIR   (JD41) probeblatt-jd41.png and .vsdx: the mechanical
//                                         engineering stencils, a pneumatic circuit and a part drawing
//   diagramiotest --write-jd44-overview DIR [--folder F]   (JD44) every master of the building
//                                         services stencils, all and in every variant (stencil_services.rs)
//   diagramiotest --write-jd44-gegenprobe DIR   (JD44) the building services stencils, the templates
//                                         hvac_plan, hvac_control and plumbing_plan, the probe sheet, every
//                                         master and every variant for the Visio counter-check
//   diagramiotest --write-jd44-probe DIR   (JD44) probeblatt-jd44.vsdx and a PNG per page: the building
//                                         services stencils, a small air handling unit and a room at 1:50
//   diagramiotest --write-jd45-overview DIR [--folder F]   (JD45) every master of the building, security
//                                         and factory stencils (stencil_bld.rs)
//   diagramiotest --write-jd45-gegenprobe DIR   (JD45) the stencils, the templates of VL-63, the probe sheet and
//                                         every master for the Visio counter-check (stencil_bld.rs)
//   diagramiotest --write-jd45-probe DIR   (JD45) probeblatt-jd45.vsdx and a PNG per page: things at 1:50,
//                                         plan symbols, a floor plan at 1:100 (stencil_bld.rs)
//   diagramiotest --write-jd30-probe DIR   (JD30) probeblatt-jd30.png and .vsdx: the electrical
//                                         stencils and a small circuit (stencil_electrical.rs)
//   diagramiotest --write-jd35-overview DIR   (JD35) <folder>-alle.png of every electrical stencil
//   diagramiotest --write-jd35-gegenprobe DIR   (JD35) the files of the Visio counter-check
//   diagramiotest --write-jd35-probe DIR   (JD35) probeblatt-jd35.png and .vsdx: the P3 electrical
//                                         stencils and the three new forms of VL-40 (stencil_electrical2.rs)
//   diagramiotest --write-jd30-gegenprobe DIR   (JD30) the electrical stencils, the template
//                                         electrical, the probe sheet and every master for the
//                                         Visio counter-check
//   diagramiotest --write-jd32-probe DIR   (JD32) probeblatt-jd32.png and .vsdx: the AWS stencils,
//                                         the group frames and a small architecture (stencil_aws.rs)
//   diagramiotest --write-jd32-gegenprobe DIR   (JD32) the AWS stencils, the template aws, the probe
//                                         sheet and every master for the Visio counter-check
//   diagramiotest --write-jd34a-probe DIR   (JD34) probeblatt-jd34a.png and .vsdx: the C4 elements,
//                                         a system context and a container diagram (stencil_arch.rs)
//   diagramiotest --write-jd34a-gegenprobe DIR   (JD34) the architecture stencils and the probe
//                                         sheet (NetLab, Kontrast) for the Visio counter-check
//   diagramiotest --write-jd34-overview DIR   (JD34) <folder>-alle.png and -alle-kontrast.png of the
//                                         smart home, escape plan and network documentation stencils
//   diagramiotest --write-jd34-probe DIR   (JD34) probeblatt-jd34.vsdx and a PNG per page: shapes, an
//                                         escape plan at 1:100, a patch panel over a switch, WLAN
//                                         coverage (stencil_building.rs)
//   diagramiotest --write-jd34-gegenprobe DIR   (JD34) the three stencils, the templates escape_plan,
//                                         smart_home and net_docs, a drawing from each starter, the
//                                         probe sheet and every master for the Visio counter-check
//   diagramiotest --write-jd39-overview DIR   (JD39) <folder>-alle.png and -alle-kontrast.png of the
//                                         wireframe and website stencils (stencil_wireframe.rs)
//   diagramiotest --write-jd39-probe DIR   (JD39) probeblatt-jd39.vsdx and a PNG per page: controls,
//                                         containers, icons, a web and a mobile wireframe, a site map
//   diagramiotest --write-jd39-gegenprobe DIR   (JD39) the fifteen stencils, the four templates, a drawing
//                                         from each starter, the probe sheet and every master for the
//                                         Visio counter-check
//   diagramiotest --write-jd42-overview DIR [--folder F]   (JD42) <folder>-alle.png and -alle-kontrast.png of the
//                                         software stencils (stencil_sw.rs)
//   diagramiotest --write-jd42-gegenprobe DIR   (JD42) the twelve stencils, the template dfd, a drawing
//                                         from each starter, the probe sheet and every master for the
//                                         Visio counter-check
//   diagramiotest --write-jd42-probe DIR   (JD42) probeblatt-jd42.vsdx and a PNG per page: data flow,
//                                         a Windows-like screen, icons, structure chart, COM, memory,
//                                         enterprise application
//   diagramiotest --write-jd36-overview DIR   (JD36) <folder>-alle.png and -alle-kontrast.png of the
//                                         business process stencils (stencil_bp.rs)
//   diagramiotest --write-jd36-probe DIR   (JD36) probeblatt-jd36.vsdx and a PNG per page: shapes, an
//                                         audit flow, a fault tree, a value stream, a House of Quality
//   diagramiotest --write-jd36-gegenprobe DIR   (JD36) the business process stencils, their templates,
//                                         a drawing from each starter, the probe sheet and every
//                                         master for the Visio counter-check
//   diagramiotest --write-jd46-probe DIR   (JD46) probeblatt-jd46.vsdx and a PNG per page: the furnishing
//                                         stencils at 1:20 beside P2 furniture, an office and a kitchen
//                                         at 1:50 (stencil_furnishing.rs)
//   diagramiotest --write-jd46-gegenprobe DIR   (JD46) the furnishing stencils, the probe sheet, every
//                                         master and a drawing for the sizes for the Visio counter-check
//   diagramiotest --write-jd46-overview DIR [--folder F]   (JD46) <folder>-alle.png and -alle-kontrast.png
//                                         of the furnishing stencils
//   diagramiotest --write-jd47-probe DIR   (JD47) probeblatt-jd47.vsdx and a PNG per page: the outdoor
//                                         stencils at 1:100, roads and sports at 1:200 and a site plan at
//                                         1:200 (stencil_site.rs)
//   diagramiotest --write-jd47-overview DIR [--folder F]   (JD47) <folder>-alle.png and -alle-kontrast.png
//                                         of the outdoor stencils
//   diagramiotest --write-jd47-gegenprobe DIR   (JD47) the outdoor stencils, the site plan and the reflected
//                                         ceiling plan, the probe sheet, every master and the sizes for the
//                                         Visio counter-check
//   diagramiotest --write-jd48-probe DIR   (JD48) probeblatt-jd48.vsdx and a PNG per page: the map stencils, a
//                                         directions map and the same as a directions map 3-D (stencil_directions.rs)
//   diagramiotest --write-jd48-gegenprobe DIR   (JD48) the map stencils, their templates, the probe sheet and every
//                                         master for the Visio counter-check
//   diagramiotest --write-jd48-overview DIR [--folder F]   (JD48) <folder>-alle.png and -alle-kontrast.png
//                                         of the map stencils
//   diagramiotest --write-jd43-overview DIR   (JD43) <folder>-alle.png and -alle-kontrast.png of the
//                                         flowchart norms and older notations (stencil_notations.rs)
//   diagramiotest --write-jd43-probe DIR   (JD43) probeblatt-jd43.vsdx and a PNG per page: shapes, an
//                                         IDEF0 diagram, an SDL process, an ORM fact type
//   diagramiotest --write-jd43-gegenprobe DIR   (JD43) the seven stencils, the templates IDEF0 and SDL,
//                                         a drawing from each starter, the probe sheet and every master
//                                         for the Visio counter-check
//   diagramiotest --write-jd37-overview DIR   (JD37) <folder>-alle.png and -alle-kontrast.png of the
//                                         3-D and perspective stencils (stencil_3d.rs)
//   diagramiotest --write-jd37-probe DIR   (JD37) probeblatt-jd37.vsdx and a PNG per page: 3-D blocks,
//                                         perspective blocks on a vanishing point, 3-D symbols
//   diagramiotest --write-jd37-gegenprobe DIR   (JD37) the 3-D stencils, the 3-D templates and
//                                         Detailliertes Netzwerk, a drawing from each starter, the probe
//                                         sheet and every master (NetLab, Kontrast) for the Visio check
//   diagramiotest --write-jd22-pages-probe DIR   (JD22 pages) probeblatt-1.png and -2.png: the
//                                         backgrounds and the borders of stencils/backgrounds on
//                                         a background page, NetLab and Kontrast (pages_probe.rs)
//   diagramiotest --write-jd22-pages-gegenprobe DIR   (JD22 pages) JD22-Seiten.vsdx: a page per
//                                         motif, combined, shared, page data, view and ruler
//                                         origin for the Visio counter-check (pages_probe.rs)
//   diagramiotest --write-jd26-gegenprobe DIR   (JD26) the general and business-graphics
//                                         stencils, their templates, a drawing from each and
//                                         every master for the Visio counter-check
//   diagramiotest --write-jd27-previews DIR    (JD27) probeblatt-jd27.png alone: the process
//                                         notations (stencil_process.rs)
//   diagramiotest --write-jd28-probe DIR   (JD28) probeblatt-jd28.png and .vsdx: the organization
//                                         chart cards, the helper shapes and a small chart
//                                         (stencil_orgchart.rs); orgchart-alle.png and
//                                         -alle-kontrast.png every master of the stencil
//   diagramiotest --write-jd49-probe DIR   (JD49) probeblatt-jd49.png and .vsdx: the eleven
//                                         organization chart styles, two small charts
//                                         (stencil_orgstyles.rs); --write-jd49-gegenprobe DIR the files
//                                         of the Visio counter-check
//   diagramiotest --write-jd33-probe DIR   (JD33) probeblatt-jd33.png and .vsdx: the timelines,
//                                         milestones, intervals, today, elapsed time and an example
//                                         with an expanded timeline (stencil_timeline.rs);
//                                         timeline-alle.png every master of the stencil
//   diagramiotest --write-jd40-probe DIR   (JD40) probeblatt-jd40.png and .vsdx: a Gantt chart, a
//                                         month with appointments, a PERT network
//                                         (stencil_schedule.rs); gantt-, calendar-, pert-alle.png
//   diagramiotest --write-jd40-gegenprobe DIR   (JD40) the schedule stencils (metric, US), the probe
//                                         sheet and its copy in the design Kontrast for the Visio
//                                         counter-check
//   diagramiotest --write-jd33-gegenprobe DIR   (JD33) the timeline stencil (metric, US), the probe
//                                         sheet and its copy in the design Kontrast for the
//                                         Visio counter-check
//   diagramiotest --write-jd28-gegenprobe DIR   (JD28) the organization chart stencil, the
//                                         template orgchart, a drawing from its starter, the
//                                         probe sheet, every master and a chart built from data
//                                         for the Visio counter-check
//   diagramiotest --write-orgchart-visio-like FILE   (JD28) JFDiagrammer's tests/orgchart_visio.vsdx:
//                                         a chart whose cards (our shapes) are marked as Visio's
//   diagramiotest --orgchart-visio FILE DIR   (JD28) the commands of the register Organigramm on
//                                         an organization chart Visio made: the tree it reads, each
//                                         command on a fresh copy as .vsdx and .png
//   diagramiotest --write-jd27-gegenprobe DIR   (JD27) the process stencils and the probe sheet
//                                         for the Visio counter-check
//   diagramiotest --write-templates DIR  (JD13) every form of JFDiagrammer's templates as .vstx,
//                                         metric and US (templates.rs)
//   diagramiotest --write-all-stencils DIR   every stencil of JFDiagrammer as .vssx, metric
//                                         and US, for visio_check (templates.rs)
//   diagramiotest --data-dump FILE       (JD18) a file's connections, recordsets, rows, links and
//                                         conflicts as diagram_io reads them (a check of files
//                                         Visio wrote; nothing of them goes into the repository)
//   diagramiotest --write-data DIR [--xlsx PATH]   (JD18) jd18-verknuepft.vsdx: a drawing with
//                                         linked data for the Visio counter-check (data.rs)
//   diagramiotest --write-link-fixture DIR   (JD18) jd18-link.vsdx and jd18-link.csv, the fixture
//                                         of JFDiagrammer's data_link.uis and
//                                         data_refresh_conflict.uis (data_fixture.rs)
//   diagramiotest --write-dg DIR         (JD19) jd19-datengrafik.vsdx: data graphics of all four kinds
//                                         and a legend for the Visio counter-check, jd19-dg.vsdx: the
//                                         fixture of JFDiagrammer's data_graphics*.uis (datagraphics.rs)
//   diagramiotest --write-report DIR     (JD19) jd19-bericht.vsdx: shapes with shape data, two
//                                         report definitions and a report table for the Visio
//                                         counter-check (reports.rs); --write-report-fixture DIR
//                                         jd19-geraete.vsdx, the fixture of JFDiagrammer's
//                                         report scripts
//   diagramiotest --write-vdx DIR        (JD16) the self-written .vdx / .vsx files and the .vsdx /
//                                         .vssx JFDiagrammer writes from them (vdx.rs)
//   diagramiotest --write-vss DIR        (JD17) the sample stencil jd17-schablone.vss (three masters
//                                        with geometry formulas; JFDiagrammer's binary_stencil.uis)
//   diagramiotest --write-vss-hostile DIR (JD17) the synthetic .vss files and their hostile
//                                         variants (vss.rs)
//   diagramiotest --write-jd21-ops DIR   (JD21) jd21-vorgaenge.vsdx: input sets of the shape
//                                         operations and JFDiagrammer's results for the Visio
//                                         counter-check (shapeops.rs)
//   diagramiotest --write-vss-overview DIR [--corpus DIR]   (JD17) every master of each local .vss
//                                         on one sheet (<stem>-alle.png), and of each .vssx Visio
//                                         saved from them (<stem>-visio-alle.png; vss.rs)
//   diagramiotest --write-jd21-jumps DIR  (JD21) JD21-Gegenprobe-Linienuebergaenge.vsdx (line
//                                         jumps: a page per style, code, direction ...) and a PNG
//                                         of each page (jumps.rs)
//   diagramiotest --compare-visio-jumps FILE  (JD21v) a drawing Visio saved after laying every
//                                         connector anew: the same laying here, the rows against
//                                         Visio's (jumps.rs)
//   diagramiotest --write-a11y-fixture DIR  (JD20) jd20-a11y.vsdx, the fixture of JFDiagrammer's
//                                         accessibility scripts (a11y.rs)
//   diagramiotest --write-jd21-groups DIR (JD21) jd21-gruppen.vsdx: Shape ändern, a group with its
//                                         behaviour cells, boundary members (groups.rs)
//   diagramiotest --write-fields DIR      feldreihenfolge.vsdx: text fields put in, taken out and
//                                         doubled, for the Visio counter-check (fields.rs)
//   diagramiotest --write-jd21-route DIR  (JD21) JD21-Gegenprobe-Routing.vsdx (a page per routing
//                                         style and direction, permeable shapes, a way by hand)
//                                         and a PNG of each page (route.rs)
//   diagramiotest --write-named-points DIR  (JD28 follow-up) named_points.vsdx (the fixture of
//                                         JFDiagrammer's glue_named.uis) and named_points-edited.vsdx
//                                         for the Visio counter-check (namedpoints.rs)
//   diagramiotest --write-point-routes DIR  (JD28 follow-up) jd28-wege-an-punkten.vsdx (connectors at
//                                         connection points, a page per routing style) and the ways
//                                         expected of Visio (pointroutes.rs)
//
// Groups:
//   samples   self-built files of all six formats: what lands where in the model (fields,
//             extras at their place, parts and relationships kept, nothing recomputed)
//   xml       hostile XML: broken syntax, entities, DOCTYPE, encodings, depth, attributes
//   limits    counts against vsdx::Limits: shapes, cells, rows, sections, formula and text
//             length; large drawings within the limits in reasonable time
//   refs      cycles of styles, masters and background pages; references that name nothing
//   rels      wrong relationships, content types, parts used twice, macros, wrong IDs
//   zip       ZIP bombs and lying archives through lib/archive (ratio, sizes, counts)
//   corpus    the local files (Zeichnung2, Zeichnung 3, Favoriten): counts against FEATURES.md
//             1.6; nothing is copied, only numbers are printed
//   render    (JD4, render.rs, drawings.rs) the viewer: display lists of self-built drawings,
//             golden images (tests/golden) through render2d's CPU path, the local pages drawn
//   export    (JD12, export.rs) PDF through pdftest's reader, SVG read back by img_svg and
//             compared with the pixels, PNG / JPEG golden images and round trips, transparency,
//             the page selection, the shapes' links
//   formulas  the formula oracle (JD6): every formula cell of the local files recomputed and
//             compared with the stored value (--show N prints N misses, locally)
//   editview  (JD7, edit_view.rs) PageView::update against a page built anew, Metrics' text
//             sizes against the drawn text, the time an edit of one of 1000 shapes takes
//   designs   (JD11, designs.rs) the own designs: their theme parts, the sample drawing written
//             and read back, golden images (tests/golden/design-*.png), applying with undo,
//             foreign parts kept, Visio's mixed scheme numbers, THEMEGUARD and locks; (JD22,
//             designs_parts.rs) designs/parts: a mix of designs, own colour sets, embellishment
//   edit      (JD7, gegenprobe.rs) static and dynamic glue through ops and glue, moved, written
//             and read back: the Connect entries and glue formulas stay, ends follow again
//   stencils  (JD9, stencils.rs) the stencil build tool: the start set, the SVG import, faults
//             (JD10, stencil_structs.rs) the structure stencils: containers, lists, lanes, callouts
//             (JD13, stencil_shapes.rs) the shape stencils: blocks, arrows, flowchart, connectors
//             (1-D masters, glue)
//             (JD26, stencil_business.rs) stencils/business: the general and business-graphics
//             stencils: parts in five languages, counts and values from shape data and control
//             points, the fishbone's glue
//             (JD27, stencil_process.rs) stencils/process: BPMN, EPK and the workflow symbols:
//             every type row of the context menu, BPMN's Disabled rows, the language, Kontrast
//             (JD36, stencil_bp.rs) stencils/bp: the business process stencils (audit, fault tree,
//             Six Sigma, House of Quality, TQM, value stream, workflow, ITIL, compliance): both
//             measures, every master dropped, every context menu row run, counts from shape data
//             (JD43, stencil_notations.rs) stencils/notations: IDEF0, SDL, miscellaneous flowchart
//             shapes, EXPRESS-G, Jackson, ORM, ROOM: both measures, every master dropped, every context
//             menu row run, the ICOM sides of IDEF0, the roles of ORM fact types
//             (JD32, stencil_aws.rs) stencils/aws: the AWS stencils, every icon against its SVG
//             file drawn by img_svg, Kontrast, every master dropped, frames as containers, glue
//   structures  (JD10, structures.rs) a container, a list, a cross-functional flowchart and a
//             callout built as JFDiagrammer builds them: relationships on both sides, written and
//             read back unchanged, members, steps and callouts carried after reading
//   templates (JD13, templates.rs) JFDiagrammer's templates built from their sources in both
//             measures: round trip, stencil windows, JFD_ cells, pages, the rule set, the
//             starters (cross-functional flowcharts, connectors, tips), to_drawing
//   data      (JD18, data.rs) external data: recordsets and connections written and read back,
//             a package as Visio writes one, a refresh saved, parts not understood kept, hostile
//             data parts
//   datagraphics  (JD19, datagraphics.rs) data graphics: the callout masters of
//             stencils/datagraphics, a graphic of all four kinds and a legend written and read
//             back with the values they show, a refresh reaching the callouts, removal; a graphic
//             stored the way Visio stores one read, kept and applied
//   reports   (JD19, reports.rs) shape report definitions in the document sheet (visPropRptN)
//             written and read back, one as Visio writes it, a broken one kept; the report table
//             shape's marks and layer; the report run on the read drawing
//   a11y      (JD20, a11y.rs) alternative text, reading order, QuickInfo, Hyperlinkbasis and a
//             relative link written and read back as Visio writes them; the accessibility check
//             on the read drawing
//   vdx       (JD16, vdx.rs) the XML formats of 2003-2010: the self-written drawing, stencil and
//             bitmap read into the model and written as .vsdx / .vssx, hostile files and
//             limits; macro projects passed through unchanged; document properties
//   shapeops  (JD21, shapeops.rs) the shape operations on rectangles, an ellipse, a turned
//             rectangle, an ArcTo shape and a shape with a hole: arcs stay arcs, the results
//             written and read back with the same rows, formulas and frames, stretched results
//   fuzz      (U25e, fuzz.rs) the readers of the VSDX family and of VDX fuzzed with a fixed seed:
//             XML parts changed with Visio's tokens and packed again; read, display lists built,
//             written and read back; no panic, every call in time, the peak memory bounded
//   vss       (JD17, vss.rs) the binary stencils of 2003-2010: compound files (cfbkit.rs) and
//             VisioDocument streams (vsskit.rs) built here, hostile variants of both, cut and
//             mutated files; the local .vss of SWDB_DE read, written as .vssx and read back, and
//             drawn against Visio's .vssx of them (skipped without the files)
//   jumps     (JD21, jumps.rs) line jumps: crossing connectors per style, code, direction, size;
//             the jumps in the display list, the cells written and read back (no geometry), the
//             SVG and PNG export
//   groups    (JD21, groups.rs) the Group Properties cells, IsDropSource and the double click
//             read back, boundary members (Relationships 7 .. 10), Change Shape Behavior cells
//             and shapes replaced by a master's instances (text, data, copied cells, glue)
//   fields    (fields.rs) text fields: the Field rows in the order of the text's marks, as Visio
//             counts them, in shapes, instances and changed shapes, written and read back; marks
//             out of order read as Visio shows them
//   route     (JD21, route.rs) routing styles with directions, permeable shapes, a way by hand:
//             the sides the ways use, the routing cells and ways written and read back, routed
//             again after reading; the local corpus' connectors (right angles, ConFixedCode 0, 3 .. 6)
//   pointglue (JD21 glue, pointglue.rs) a control point glued to a connection point, new
//             connection points and their kinds, points made at a vertex and a handle, an end on
//             a guide: Connect entries, rows and formulas written and read back, following after
//             reading
//   namedpoints (JD28 follow-up, namedpoints.rs) connection points with names, inherited, deleted and
//             added: glued, edited, written and read back, following after reading
//   pointroutes (JD28 follow-up, pointroutes.rs) the ways of connectors at connection points in five
//             routing styles: not along the shapes, at named points as at numbered ones, written and
//             read back, after a move
//
// Why an app of its own and not codectest: codectest is the image codecs' runner (with the
// assembly-parity protocol and every image codec linked); the diagram codecs grow with JD5
// (round trip), JD6 (formula oracle) and JD12 (exports), and their tests belong next to them.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

// (JD20) alternative text, reading order, QuickInfo, Hyperlinkbasis
mod a11y;
mod build;
mod cfbkit;
mod corpus;
// (JD18) external data: connections, recordsets, linked shapes
mod data;
mod data_fixture;
// (JD19) data graphics
mod datagraphics;
mod designs;
// (JD22 designs) parts of designs, own colour sets, the embellishment level
mod designs_parts;
mod drawings;
mod dump;
mod edit_view;
mod export;
// text fields: the order of their rows
mod fields;
mod formulas;
mod gegenprobe;
mod hostile;
mod hostile_write;
// (JD21) line jumps
mod jumps;
// (JD21 glue) control points, connection points, vertices, handles and guides glued
mod pointglue;
// (JD28 follow-up) named connection points
mod namedpoints;
// (JD28 follow-up) the ways at connection points
mod pointroutes;
mod pkg;
// (JD22 pages)
mod pages_probe;
// (JD12) pdftest's independent PDF reader checks the exported PDFs
#[path = "../../pdftest/src/reader.rs"]
mod pdfreader;
mod render;
// (JD19) shape reports
mod reports;
mod roundtrip;
// (JD21) routing styles, permeable shapes, a way by hand
mod route;
mod samples;
// (JD21) the shape operations
mod shapeops;
// (JD21) groups, boundary members, Shape ändern
mod groups;
mod stencil_3d;
mod stencil_aws;
// (JD34) the architecture stencils: C4
mod stencil_arch;
mod stencil_building;
mod stencil_wireframe;
// (JD42) the software stencils: data flow, structure chart, COM, memory, Windows-like screens
mod stencil_sw;
// (JD36) the business process stencils of P3
mod stencil_bp;
// (U25e) fixed-seed fuzzing of the readers
#[path = "../../codectest/fuzzkit.rs"]
#[allow(dead_code)]
mod fuzzkit;
mod fuzz;
mod stencil_business;
mod stencil_layers;
mod stencil_rules;
mod jd52;
// (JD43) the flowchart norms and the older software notations of P3
mod stencil_notations;
// (JD30) the electrical stencils
mod stencil_electrical;
mod stencil_furnishing;
mod stencil_site;
// (JD48) the map stencils (Karte und Wegbeschreibung)
mod stencil_directions;
// (JD35) the P3 electrical stencils
mod stencil_electrical2;
// (JD38) the process engineering stencils
mod stencil_pid;
// (JD41) the mechanical engineering stencils
mod stencil_mech;
// (JD44) the building services stencils
mod stencil_services;
// (JD45) the building, security and factory stencils
mod stencil_bld;
mod stencil_process;
mod stencil_network;
mod stencil_orgchart;
// (JD49) the ten other organization chart styles
mod stencil_orgstyles;
mod stencil_timeline;
mod stencil_schedule;
mod stencil_overview;
mod stencil_plans;
mod stencil_shapes;
mod stencil_software;
mod stencil_structs;
mod stencils;
mod structures;
mod svgdump;
mod symbol_sheet;
mod templates;
mod vdx;
mod vdx_sample;
mod vss;
mod vss_sample;
mod vsskit;
mod zipkit;

/// a refusal must come within this many microseconds
pub const QUICK_US: u64 = 1_000_000;

/// the check harness
pub struct H {
    pub ok: u32,
    pub failed: u32,
    /// --only A,B: the names' prefixes that run (empty: all)
    only: Vec<String>,
    /// --except A,B: the names' prefixes that don't, even when --only names them (the scripts
    /// tests/vsdx*.uis split the groups so: each of their runs stays within the script timeout)
    except: Vec<String>,
}

/// "a,b" -> ["a", "b"] (empty parts dropped)
fn prefixes(v: Option<String>) -> Vec<String> {
    v.map(|s| s.split(',').filter(|p| !p.is_empty()).map(String::from).collect()).unwrap_or_default()
}

impl H {
    pub fn on(&self, name: &str) -> bool {
        (self.only.is_empty() || self.only.iter().any(|o| name.starts_with(o.as_str()))) && !self.except.iter().any(|e| name.starts_with(e.as_str()))
    }
    /// whether a group runs: `on`, or --only names one of its checks (each check then asks `on`)
    pub fn under(&self, group: &str) -> bool {
        (self.only.is_empty() || self.only.iter().any(|o| group.starts_with(o.as_str()) || o.starts_with(group))) && !self.except.iter().any(|e| group.starts_with(e.as_str()))
    }
    pub fn check(&mut self, name: &str, cond: bool, what: String) {
        if cond {
            self.ok += 1;
            out(&format!("ok   {name}: {what}\n"));
        } else {
            self.failed += 1;
            out(&format!("FAIL {name}: {what}\n"));
        }
    }
    /// f() must give `want` within QUICK_US
    pub fn quick<T: PartialEq + core::fmt::Debug>(&mut self, name: &str, want: T, f: impl FnOnce() -> T) {
        let t0 = plat::time_us();
        let r = f();
        let us = plat::time_us().wrapping_sub(t0);
        let what = format!("{r:?} (want {want:?}) in {} ms", us / 1000);
        self.check(name, r == want && us < QUICK_US, what);
    }
}

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn run() -> i32 {
    let args: Vec<String> = plat::args().into_iter().skip(1).collect();
    if let Some(dir) = arg(&args, "--write-samples") {
        return samples::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-golden") {
        return render::write_golden(&dir);
    }
    if let Some(dir) = arg(&args, "--write-drawings") {
        return render::write_drawings(&dir);
    }
    if let Some(dir) = arg(&args, "--render-corpus") {
        let width = arg(&args, "--width").and_then(|w| w.parse().ok()).unwrap_or(2000);
        return render::render_corpus(&dir, arg(&args, "--corpus"), width);
    }
    if let Some(dir) = arg(&args, "--write-export-golden") {
        return export::write_golden(&dir);
    }
    if let Some(dir) = arg(&args, "--write-exports") {
        return export::write_exports(&dir, arg(&args, "--corpus"));
    }
    if let Some(dir) = arg(&args, "--write-stencils") {
        return stencils::write(&dir);
    }
    if let Some(reps) = arg(&args, "--growth") {
        return formulas::growth_table(reps.parse().unwrap_or(5));
    }
    if let Some(dir) = arg(&args, "--symbol-sheet") {
        // (JD13) every SVG of a folder on one sheet (the shared network symbols)
        let path = args.iter().position(|a| a == "--symbol-sheet").and_then(|i| args.get(i + 2)).cloned().unwrap_or_else(|| String::from("symbols.png"));
        return symbol_sheet::write(&dir, &path, arg(&args, "--cols").and_then(|c| c.parse().ok()).unwrap_or(6));
    }
    if let Some(dir) = arg(&args, "--write-network-gegenprobe") {
        // (JD13) a network plan and a rack drawing for a look in Visio
        return stencil_network::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-network-previews") {
        // (JD13) the network symbols and a rack with devices
        return stencil_network::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-stencil-previews") {
        // (JD26) probeblatt-jd26.png: the general and business-graphics stencils
        return stencil_structs::previews(&dir)
            .max(stencil_shapes::previews(&dir))
            .max(stencil_overview::write_all(&dir))
            .max(stencil_business::previews(&dir))
            .max(stencil_process::previews(&dir));
    }
    if let Some(dir) = arg(&args, "--write-jd27-previews") {
        // (JD27) probeblatt-jd27.png: the process notations alone
        return stencil_process::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd27-gegenprobe") {
        // (JD27) the stencils and the probe sheet for the Visio counter-check
        return stencil_process::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd33-gegenprobe") {
        // (JD33) the stencil, the probe sheet and its Kontrast copy for the Visio counter-check
        return stencil_timeline::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd40-gegenprobe") {
        // (JD40) the schedule stencils, the probe sheet and its Kontrast copy for the Visio counter-check
        return stencil_schedule::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd40-probe") {
        // (JD40) probeblatt-jd40.png and .vsdx: Gantt chart, month calendar, PERT network; every master
        return stencil_schedule::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd33-probe") {
        // (JD33) probeblatt-jd33.png and .vsdx: timelines, milestones, intervals; every master
        return stencil_timeline::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd28-probe") {
        // (JD28) probeblatt-jd28.png and .vsdx: the organization chart; every master
        return stencil_orgchart::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd49-probe") {
        // (JD49) probeblatt-jd49.png and .vsdx: the organization chart styles
        return stencil_orgstyles::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd49-gegenprobe") {
        // (JD49) the stencils, drawings with every master and switched charts for Visio
        return stencil_orgstyles::gegenprobe(&dir);
    }
    if let Some(file) = arg(&args, "--write-orgchart-visio-like") {
        // (JD28) the fixture of JFDiagrammer's orgchart_visio.uis
        return stencil_orgchart::visio_like(&file);
    }
    if let Some(i) = args.iter().position(|a| a == "--orgchart-visio") {
        // (JD28) the commands on an organization chart of Visio's
        return match (args.get(i + 1), args.get(i + 2)) {
            (Some(file), Some(dir)) => stencil_orgchart::visio_ops(file, dir),
            _ => {
                out("error: --orgchart-visio FILE DIR\n");
                2
            }
        };
    }
    if let Some(dir) = arg(&args, "--write-jd28-gegenprobe") {
        // (JD28) the stencil, the template and drawings for the Visio counter-check
        return stencil_orgchart::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd52-gegenprobe") {
        // (JD52) the files of the Visio counter-check of the gaps P1/P2
        return jd52::gegenprobe(&dir);
    }
    if let Some(i) = args.iter().position(|a| a == "--write-overview") {
        // (JD52) <folder>-alle.png and -alle-kontrast.png of the stencils named
        let (Some(folders), Some(dir)) = (args.get(i + 1), args.get(i + 2)) else {
            out("error: --write-overview FOLDERS DIR\n");
            return 2;
        };
        let mut ok = true;
        for f in folders.split(',').filter(|f| !f.is_empty()) {
            match crate::templates::SOURCES.iter().find(|s| s.0 == "stencils" && s.1 == f) {
                Some(s) => ok &= stencil_overview::write(dir, s.1),
                None => {
                    out(&format!("error: no stencil folder {f}\n"));
                    ok = false;
                }
            }
        }
        return if ok { 0 } else { 1 };
    }
    if let Some(dir) = arg(&args, "--write-jd29-overview") {
        // (JD29) <folder>-alle.png and -alle-kontrast.png of the software and database stencils
        let mut ok = true;
        for f in stencil_software::FOLDERS {
            ok &= stencil_overview::write(&dir, f);
        }
        return if ok { 0 } else { 1 };
    }
    if let Some(dir) = arg(&args, "--write-jd36-overview") {
        // (JD36) <folder>-alle.png and -alle-kontrast.png of the business process stencils
        return stencil_bp::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd36-probe") {
        // (JD36) probeblatt-jd36.vsdx and a PNG per page
        return stencil_bp::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd36-gegenprobe") {
        // (JD36) the stencils, templates and drawings for the Visio counter-check
        return stencil_bp::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd47-overview") {
        // (JD47) <folder>-alle.png and -alle-kontrast.png of the outdoor stencils
        return stencil_site::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd47-gegenprobe") {
        // (JD47) the files of the Visio counter-check of the outdoor stencils
        return stencil_site::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd47-probe") {
        // (JD47) probeblatt-jd47.vsdx and a PNG per page
        return stencil_site::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd46-overview") {
        // (JD46) <folder>-alle.png and -alle-kontrast.png of the furnishing stencils
        return stencil_furnishing::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd46-gegenprobe") {
        // (JD46) the stencils and drawings for the Visio counter-check
        return stencil_furnishing::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd46-probe") {
        // (JD46) probeblatt-jd46.vsdx and a PNG per page
        return stencil_furnishing::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd48-overview") {
        // (JD48) <folder>-alle.png and -alle-kontrast.png of the map stencils
        return stencil_directions::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd48-probe") {
        // (JD48) probeblatt-jd48.vsdx and a PNG per page
        return stencil_directions::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd48-gegenprobe") {
        // (JD48) the stencils, the templates of VL-64 and their starters, the probe sheet and every shape for Visio
        return stencil_directions::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd43-overview") {
        // (JD43) <folder>-alle.png and -alle-kontrast.png of the flowchart norms and older notations
        return stencil_notations::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd43-probe") {
        // (JD43) probeblatt-jd43.vsdx and a PNG per page
        return stencil_notations::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd43-gegenprobe") {
        // (JD43) the stencils, templates and drawings for the Visio counter-check
        return stencil_notations::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd34-overview") {
        // (JD34) <folder>-alle.png and -alle-kontrast.png of the building and network stencils
        return stencil_building::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd34-gegenprobe") {
        // (JD34) the stencils, templates and drawings for the Visio counter-check
        return stencil_building::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd39-overview") {
        // (JD39) <folder>-alle.png and -alle-kontrast.png of the wireframe and website stencils
        return stencil_wireframe::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd39-gegenprobe") {
        // (JD39) the stencils, templates and drawings for the Visio counter-check
        return stencil_wireframe::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd39-probe") {
        // (JD39) probeblatt-jd39.vsdx and a PNG per page
        return stencil_wireframe::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd42-overview") {
        // (JD42) <folder>-alle.png and -alle-kontrast.png of the software stencils
        return stencil_sw::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd42-gegenprobe") {
        // (JD42) the stencils, the template dfd and drawings for the Visio counter-check
        return stencil_sw::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd42-probe") {
        // (JD42) probeblatt-jd42.vsdx and a PNG per page
        return stencil_sw::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd37-overview") {
        // (JD37) <folder>-alle.png and -alle-kontrast.png of the 3-D and perspective stencils
        return stencil_3d::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd37-gegenprobe") {
        // (JD37) the 3-D stencils, templates and drawings for the Visio counter-check
        return stencil_3d::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd37-probe") {
        // (JD37) probeblatt-jd37.vsdx and a PNG per page
        return stencil_3d::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd34-probe") {
        // (JD34) probeblatt-jd34.vsdx and a PNG per page
        return stencil_building::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd31-overview") {
        // (JD31) <folder>-alle.png and -alle-kontrast.png of the plan stencils
        return stencil_plans::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd31-gegenprobe") {
        // (JD31) the stencils, templates and drawings for the Visio counter-check
        return stencil_plans::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd31-probe") {
        // (JD31) probeblatt-jd31.vsdx and a PNG per page
        return stencil_plans::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd29-gegenprobe") {
        // (JD29) the stencils, templates and drawings for the Visio counter-check
        return stencil_software::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd32-probe") {
        // (JD32) probeblatt-jd32.png and .vsdx: the AWS stencils and a small architecture
        return stencil_aws::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd32-gegenprobe") {
        // (JD32) the AWS stencils, the template and drawings for the Visio counter-check
        return stencil_aws::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd38-overview") {
        // (JD38) <folder>-alle.png, -alle-kontrast.png, -varianten.png of the process stencils
        return stencil_pid::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd38-gegenprobe") {
        // (JD38) the files of the Visio counter-check of the process stencils
        return stencil_pid::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd38-probe") {
        // (JD38) probeblatt-jd38.png and .vsdx: the process engineering stencils
        return stencil_pid::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd41-overview") {
        // (JD41) <folder>-alle.png, -alle-kontrast.png, -varianten.png of the mechanical stencils
        return stencil_mech::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd41-gegenprobe") {
        // (JD41) the files of the Visio counter-check of the mechanical stencils
        return stencil_mech::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd41-probe") {
        // (JD41) probeblatt-jd41.png and .vsdx: the mechanical engineering stencils
        return stencil_mech::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd44-overview") {
        // (JD44) <folder>-alle.png, -alle-kontrast.png, -varianten.png of the building services stencils
        return stencil_services::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd44-gegenprobe") {
        // (JD44) the files of the Visio counter-check of the building services stencils
        return stencil_services::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd44-probe") {
        // (JD44) probeblatt-jd44.vsdx and a PNG per page: the building services stencils
        return stencil_services::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd45-overview") {
        // (JD45) <folder>-alle.png and -alle-kontrast.png of the building stencils
        return stencil_bld::overview(&dir, arg(&args, "--folder").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-jd45-gegenprobe") {
        // (JD45) the files of the Visio counter-check of the building stencils
        return stencil_bld::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd45-probe") {
        // (JD45) probeblatt-jd45.vsdx and a PNG per page
        return stencil_bld::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd30-probe") {
        // (JD30) probeblatt-jd30.png and .vsdx: the electrical stencils
        return stencil_electrical::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd35-overview") {
        // (JD35) <folder>-alle.png and -alle-kontrast.png of the electrical stencils
        return stencil_electrical2::overview(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd35-gegenprobe") {
        // (JD35) the electrical stencils, the forms of VL-40 and drawings for the Visio counter-check
        return stencil_electrical2::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd35-probe") {
        // (JD35) probeblatt-jd35.png and .vsdx: the P3 electrical stencils, and the new forms of VL-40
        return stencil_electrical2::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd30-gegenprobe") {
        // (JD30) the stencils, the template and drawings for the Visio counter-check
        return stencil_electrical::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd34a-probe") {
        // (JD34) probeblatt-jd34a.png and .vsdx: the C4 stencil
        return stencil_arch::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd34a-gegenprobe") {
        // (JD34) the architecture stencils and the probe sheet for the Visio counter-check
        return stencil_arch::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd29-probe") {
        // (JD29) probeblatt-jd29.png and .vsdx: the software and database stencils
        return stencil_software::previews(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd22-pages-gegenprobe") {
        // (JD22 pages) the backgrounds, borders and page settings for the Visio counter-check
        return pages_probe::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd22-pages-probe") {
        // (JD22 pages) the backgrounds and borders on a background page
        return pages_probe::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd26-gegenprobe") {
        // (JD26) the stencils, templates and drawings for the Visio counter-check
        return stencil_business::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-gegenprobe") {
        // (JD7) the glue drawing, (JD10) the structures drawing
        return gegenprobe::write(&dir).max(structures::write(&dir));
    }
    if let Some(dir) = arg(&args, "--write-design-golden") {
        return designs::write_golden(&dir);
    }
    if let Some(dir) = arg(&args, "--design-probe") {
        return designs::probe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd22-designs") {
        // (JD22 designs) the parts of designs for the Visio counter-check
        return designs_parts::gegenprobe(&dir);
    }
    if let Some(dir) = arg(&args, "--write-templates") {
        return templates::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-all-stencils") {
        return templates::write_stencils(&dir);
    }
    if let Some(dir) = arg(&args, "--write-vdx") {
        // (JD16) the self-written .vdx / .vsx and what JFDiagrammer writes from them
        return vdx::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-link-fixture") {
        // (JD18) the drawing and the text file of JFDiagrammer's data scripts
        return data_fixture::write(&dir);
    }
    if let Some(file) = arg(&args, "--data-dump") {
        // (JD18) the data parts of a file as diagram_io reads them (Visio's own files, locally)
        return data::dump(&file);
    }
    if let Some(dir) = arg(&args, "--write-data") {
        // (JD18) the drawing with linked data for the Visio counter-check
        return data::write_check(&dir, arg(&args, "--xlsx").as_deref());
    }
    if let Some(dir) = arg(&args, "--write-dg") {
        // (JD19) the data graphics for the Visio counter-check and JFDiagrammer's scripts
        return datagraphics::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-a11y-fixture") {
        // (JD20) the drawing of JFDiagrammer's accessibility scripts
        return a11y::write_fixture(&dir);
    }
    if let Some(dir) = arg(&args, "--write-report-fixture") {
        // (JD19) the drawing of JFDiagrammer's report scripts
        return reports::write_fixture(&dir);
    }
    if let Some(dir) = arg(&args, "--write-report") {
        // (JD19) the drawing with report definitions and a report table for the Visio counter-check
        return reports::write_check(&dir);
    }
    if let Some(dir) = arg(&args, "--write-vss-overview") {
        // (JD17) every master of each local .vss on one sheet
        return vss::write_overview(&dir, arg(&args, "--corpus"));
    }
    if let Some(dir) = arg(&args, "--write-vss") {
        // (JD17) the sample stencil jd17-schablone.vss (JFDiagrammer's tests/binary_stencil.uis)
        return vss_sample::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-vss-hostile") {
        // (JD17) the synthetic .vss files and their hostile variants
        return vss::write_hostile(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd21-jumps") {
        // (JD21) the line jumps drawing for the Visio counter-check, a PNG per page
        return jumps::write(&dir);
    }
    if let Some(file) = arg(&args, "--compare-visio-jumps") {
        // (JD21v) line jumps laid here against a file Visio laid anew
        return jumps::compare(&file);
    }
    if let Some(dir) = arg(&args, "--write-jd21-groups") {
        // (JD21) groups, boundary members, Shape ändern for the Visio counter-check
        return groups::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-fields") {
        // the text fields' drawing for the Visio counter-check
        return fields::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd21-route") {
        // (JD21) the routing styles drawing for the Visio counter-check, a PNG per page
        return route::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-named-points") {
        // (JD28 follow-up) named connection points: JFDiagrammer's fixture, the Visio counter-check
        return namedpoints::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-point-routes") {
        // (JD28 follow-up) ways at connection points for the Visio counter-check
        return pointroutes::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-jd21-ops") {
        // (JD21) the shape operations for the Visio counter-check
        return shapeops::write(&dir);
    }
    if let Some(dir) = arg(&args, "--write-probe") {
        return roundtrip::write_probe(&dir, arg(&args, "--corpus").as_deref());
    }
    let check = args.iter().any(|a| a == "--check");
    let corpus_dir = arg(&args, "--corpus");
    if !check && corpus_dir.is_none() {
        out("Aufruf: diagramiotest --check [--only A,B] [--except C,D] [--corpus DIR] | --corpus DIR | --write-samples DIR | --write-golden DIR | --write-drawings DIR | --render-corpus DIR [--width PX] | --write-stencils DIR | --write-stencil-previews DIR | --write-gegenprobe DIR\n");
        return 2;
    }
    let mut h = H { ok: 0, failed: 0, only: prefixes(arg(&args, "--only")), except: prefixes(arg(&args, "--except")) };
    let t0 = plat::time_us();
    if check {
        if h.on("samples") {
            samples::run(&mut h);
        }
        hostile::run(&mut h);
        if h.on("render") {
            render::run(&mut h);
        }
        if h.on("export") {
            export::run(&mut h);
        }
        if h.on("editview") {
            edit_view::run(&mut h);
        }
        if h.on("edit") {
            gegenprobe::check(&mut h);
        }
        if h.on("designs") {
            designs::check(&mut h);
            // (JD22 designs) designs/parts/...
            designs_parts::check(&mut h);
        }
        roundtrip::run(&mut h, corpus_dir.as_deref());
        if h.on("stencils") {
            stencils::run(&mut h);
            stencil_structs::run(&mut h);
            stencil_shapes::run(&mut h);
        }
        if h.on("structures") {
            structures::check(&mut h);
        }
        // (JD13) the network and rack stencils
        if h.on("stencils/network") {
            stencil_network::run(&mut h);
        }
        // (JD26) the general and business-graphics stencils
        if h.on("stencils/business") {
            stencil_business::run(&mut h);
        }
        // (JD52, SH-G02) layers and shape categories of the stencils
        if h.on("stencils/layers") {
            stencil_layers::run(&mut h);
        }
        // (JD52) what Visio reads differently: figures of one section, part of a text block
        if h.on("stencils/rules") {
            stencil_rules::run(&mut h);
        }
        // (JD27) the process notations
        if h.on("stencils/process") {
            stencil_process::run(&mut h);
        }
        // (JD29) the software and database stencils
        if h.on("stencils/software") {
            stencil_software::run(&mut h);
        }
        // (JD38) the process engineering stencils
        if h.on("stencils/pid") {
            stencil_pid::run(&mut h);
        }
        // (JD41) the mechanical engineering stencils
        if h.on("stencils/mech") {
            stencil_mech::run(&mut h);
        }
        // (JD44) the building services stencils
        if h.on("stencils/services") {
            stencil_services::run(&mut h);
        }
        // (JD45) the building, security and factory stencils
        if h.on("stencils/bld") {
            stencil_bld::run(&mut h);
        }
        // (JD30) the electrical stencils
        if h.on("stencils/electrical") {
            stencil_electrical::run(&mut h);
        }
        // (JD32) the AWS architecture stencils (the official icons, unchanged)
        if h.under("stencils/aws") {
            stencil_aws::run(&mut h);
        }
        // (JD34) the architecture stencils: C4
        if h.on("stencils/architecture") {
            stencil_arch::run(&mut h);
        }
        // (JD31) the plan stencils: walls, doors and windows, furniture, dimensions, title blocks
        if h.on("stencils/plans") {
            stencil_plans::run(&mut h);
        }
        // (JD37) the 3-D and perspective stencils
        if h.on("stencils/3d") {
            stencil_3d::run(&mut h);
        }
        // (JD34) smart home, escape plans, network documentation
        if h.on("stencils/building") {
            stencil_building::run(&mut h);
        }
        // (JD39) the wireframe and website stencils
        if h.on("stencils/wireframe") {
            stencil_wireframe::run(&mut h);
        }
        // (JD46) the furnishing stencils
        if h.on("stencils/furnishing") {
            stencil_furnishing::run(&mut h);
        }
        // (JD47) the outdoor stencils
        if h.on("stencils/outdoor") {
            stencil_site::run(&mut h);
        }
        // (JD48) the map stencils
        if h.on("stencils/directions") {
            stencil_directions::run(&mut h);
        }
        // (JD42) the software stencils
        if h.on("stencils/sw") {
            stencil_sw::run(&mut h);
        }
        // (JD36) audit, fault tree, Six Sigma, House of Quality, TQM, value stream, symbols
        if h.on("stencils/bp") {
            stencil_bp::run(&mut h);
        }
        // (JD43) IDEF0, SDL, miscellaneous flowchart shapes, EXPRESS-G, Jackson, ORM, ROOM
        if h.on("stencils/notations") {
            stencil_notations::run(&mut h);
        }
        // (JD28) the organization chart stencil and template
        if h.on("stencils/orgchart") {
            stencil_orgchart::run(&mut h);
        }
        // (JD49) the ten other organization chart styles
        if h.under("stencils/orgstyles") {
            stencil_orgstyles::run(&mut h);
        }
        // (JD33) the timeline stencil and diagram_core::timeline
        if h.under("stencils/timeline") {
            stencil_timeline::run(&mut h);
        }
        // (JD40) the schedule stencils and diagram_core::gantt, calendar, pert
        if h.under("stencils/schedule") {
            stencil_schedule::run(&mut h);
        }
        if h.on("templates") {
            templates::run(&mut h);
        }
        // (JD16) the XML formats of 2003-2010, the macro parts, the document properties
        if h.on("vdx") {
            vdx::run(&mut h);
        }
        // (JD18) external data (DF-12)
        if h.on("data") {
            data::run(&mut h);
        }
        // (JD21) the shape operations
        if h.on("shapeops") {
            shapeops::check(&mut h);
        }
        // (JD21) groups, boundary members, Shape ändern
        if h.on("groups") {
            groups::check(&mut h);
        }
        // the order of text fields
        if h.on("fields") {
            fields::check(&mut h);
        }
        // (JD19) data graphics
        if h.on("datagraphics") {
            datagraphics::run(&mut h);
        }
        // (JD19) shape reports (DA-09)
        if h.on("reports") {
            reports::run(&mut h);
        }
        // (JD20) the accessibility cells (a11y.rs checks `under` itself)
        a11y::run(&mut h);
        // (JD17) the binary stencils of 2003-2010 (subgroups vss/cfb, vss/stream ...)
        vss::run(&mut h);
        if h.on("vss/sample") {
            vss_sample::run(&mut h);
        }
        // (U25e) the readers of the VSDX family and of VDX fuzzed with a fixed seed
        if h.under("fuzz") {
            fuzz::run(&mut h);
        }
        // (JD21) line jumps
        if h.on("jumps") {
            jumps::check(&mut h);
        }
        // (JD21) routing styles, permeable shapes, a way by hand
        if h.on("route") {
            route::check(&mut h, corpus_dir.clone());
        }
        // (JD21 glue) glue of control points, to vertices, handles, guides; new connection points
        if h.on("pointglue") {
            pointglue::check(&mut h);
        }
        // (JD28 follow-up) named connection points
        if h.on("namedpoints") {
            namedpoints::check(&mut h);
        }
        // (JD28 follow-up) the ways at connection points
        if h.on("pointroutes") {
            pointroutes::check(&mut h);
        }
    }
    if h.on("corpus") {
        corpus::run(&mut h, corpus_dir.clone());
    }
    if h.on("render") || h.on("corpus") {
        render::corpus(&mut h, corpus_dir.clone());
    }
    if h.on("formulas") {
        formulas::run(&mut h, corpus_dir, arg(&args, "--show").and_then(|n| n.parse().ok()).unwrap_or(0));
    }
    out(&format!("diagramiotest: {} ok, {} failed ({} ms)\n", h.ok, h.failed, plat::time_us().wrapping_sub(t0) / 1000));
    if h.failed == 0 { 0 } else { 1 }
}

rt::main!(run());
