// tests of the design model: the theme parts of the own designs read back through the
// engine's and the viewer's theme readers

use super::catalog;
use crate::formula::Theme;
use crate::render::ThemeInfo;

#[test]
fn parts_read_back() {
    for d in catalog::all() {
        let xml = d.theme_xml();
        let info = ThemeInfo::parse(&xml).expect("a theme");
        assert_eq!(info.name, d.name);
        assert_eq!(info.scheme_ids, [Some(d.id), Some(d.id), Some(d.id), Some(d.id)], "{}", d.name);
        assert_eq!(info.colors[4], Some(d.colors[4]));
        assert_eq!(info.variations.len(), 4);
        for (k, v) in d.variants.iter().enumerate() {
            assert_eq!(info.variations[k][0], Some(v.colors[0]));
        }
        assert_eq!(info.background, Some(d.background));
        assert_eq!(info.minor_font, d.minor_font);
        let t = Theme::parse(&xml);
        assert!(!t.tree.elems.is_empty());
        let text = core::str::from_utf8(&xml).unwrap();
        assert!(text.contains("http://schemas.microsoft.com/office/visio/2012/theme"));
        assert_eq!(text.matches("<vt:lineStyle>").count(), d.shapes.lines.len() + d.connectors.lines.len() + 2);
    }
}

// (JD22 designs) a component of another part: the five numbers of the mixed part, the mark,
// the name of the component, the theme's own name and variant styles kept
#[test]
fn splice_components() {
    use super::apply::Ids;
    use super::parts::{component_id, component_name, is_mix, splice, Kind};
    let (n, c) = (catalog::netlab(), catalog::contour());
    let (nx, cx) = (n.theme_xml(), c.theme_xml());
    for (k, kind) in Kind::ALL.iter().enumerate() {
        let mixed = splice(&nx, &cx, *kind).expect("spliced");
        assert!(is_mix(&mixed) && !is_mix(&nx));
        let mut want = [n.id; 5];
        want[k + 1] = c.id;
        assert_eq!(Ids::of_part(&mixed).map(|i| i.ids), Some(want), "{kind:?}");
        assert_eq!(component_id(&mixed, *kind), Some(c.id));
        assert_eq!(component_name(&mixed, *kind), "Contour");
        let info = ThemeInfo::parse(&mixed).expect("a theme");
        assert_eq!(info.name, "NetLab");
        let text = core::str::from_utf8(&mixed).unwrap();
        assert_eq!(text.matches("<vt:variationStyleScheme ").count(), 4);
        // splicing back gives NetLab's numbers again
        let again = splice(&mixed, &nx, *kind).expect("back");
        assert_eq!(Ids::of_part(&again).map(|i| i.ids), Some([n.id; 5]));
    }
    // the effect scheme's lists and font styles go together
    let mixed = splice(&nx, &cx, Kind::Effects).unwrap();
    let t = core::str::from_utf8(&mixed).unwrap();
    let c_lines = core::str::from_utf8(&cx).unwrap();
    let part = |s: &str, a: &str, b: &str| -> alloc::string::String { alloc::string::String::from(&s[s.find(a).unwrap()..s.find(b).unwrap()]) };
    assert_eq!(part(t, "<vt:fmtSchemeLineStyles>", "</vt:fmtSchemeLineStyles>"), part(c_lines, "<vt:fmtSchemeLineStyles>", "</vt:fmtSchemeLineStyles>"));
    assert_eq!(part(t, "<vt:fontStyles>", "</vt:fontStyles>"), part(c_lines, "<vt:fontStyles>", "</vt:fontStyles>"));
}

// (JD22 designs) USE("{GUID}") and GUIDs in either spelling
#[test]
fn use_argument_and_guids() {
    use crate::formula::{same_guid, use_argument};
    assert_eq!(use_argument("USE(\"{1F70-AB}\")").as_deref(), Some("{1F70-AB}"));
    assert_eq!(use_argument(" use( \"Name\" )").as_deref(), Some("Name"));
    assert_eq!(use_argument("65535"), None);
    assert!(same_guid(Some("{abc-1}"), Some("ABC-1")));
    assert!(!same_guid(Some("{abc-1}"), None));
}

#[test]
fn own_ids_are_distinct_and_high() {
    let all = catalog::all();
    for (i, d) in all.iter().enumerate() {
        assert!(d.id >= super::FIRST_ID && d.id < 65534);
        assert!(all[i + 1..].iter().all(|e| e.id != d.id));
        assert_eq!(catalog::by_id(d.id).as_ref(), Some(d));
        // the conventions of the module comment
        assert_eq!(d.shapes.fonts[0].color, super::Clr::slot(super::Slot::Dk1));
        assert!(d.connectors.lines[0].end != 0);
        assert_eq!(d.shapes.fills.len(), 6);
        assert_eq!(d.shapes.lines.len(), 6);
        assert_eq!(d.shapes.effects.len(), 6);
        assert_eq!(d.shapes.fonts.len(), 6);
        assert_eq!(d.connectors.lines.len(), 3);
        // what Visio reads (the user's Visio, 2026-11-19): variant styles name 1 .. 5 only, fill
        // colours are the placeholder with transforms
        for v in &d.variants {
            for st in &v.styles {
                assert!([st.fill, st.line, st.effect, st.font].iter().all(|k| (1..=5).contains(k)), "{} {st:?}", d.name);
            }
        }
        for f in d.shapes.fills.iter().chain(&d.shapes.backgrounds).chain(&d.connectors.fills) {
            assert!(matches!(f.color, super::Clr::Scheme(super::Slot::Ph, _)), "{} {f:?}", d.name);
        }
    }
    assert_eq!(all[0].name, "NetLab");
}

// (JD22) an own colour set is known by its colour scheme's number
#[test]
fn a_colour_sets_guid_carries_its_number() {
    use crate::design::parts::{is_set_number, ColorSet};
    use alloc::string::String;
    let set = |guid: String| ColorSet { name: String::new(), guid, colors: [0; 9] };
    let g = ColorSet::guid_for(&["JFDiagrammer", "Probe"]);
    assert_eq!(g.len(), 38, "{g}");
    assert_eq!(g, ColorSet::guid_for(&["JFDiagrammer", "Probe"]));
    let n = set(g.clone()).number().expect("a number");
    assert!(is_set_number(n) && ColorSet::guid_of(n) == g);
    assert_eq!(set(String::from("{607B9721-4772-4316-8E40-00608CF305B2}")).number(), None, "Visio's custom scheme");
    assert_eq!(set(String::from("{4A464443-0001-4000-8E40-00608CF305B2}")).number(), None, "no set's number");
}
