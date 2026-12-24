// `cargo jflib mac [-p PKG] [--release] [--arch aarch64|x86_64] [--run [-- ARGS]]` -- the app as NAME.app
// for macOS (docs/APPLE.md AP7c): one program for every Mac (docs/INTEL_MAC.md), built for
// aarch64-apple-darwin and x86_64-apple-darwin and joined by lipo (--arch: one of them only, quicker
// while developing), Info.plist from PACKAGE (display,
// version, app_id, filetypes= as document types -- "own" ones exported as the app's types --,
// schemes= as URL types; browser=1: http and https as the web URL type and the web documents with
// their system types, so macOS lists the app as a web browser; the languages of src/locales/ui.tsv
// as the bundle's localizations: without them macOS takes the app for an English one and VoiceOver
// reads its texts with an English voice), the icon as NAME.icns from res/app_*.png, the licences of
// every crate it is built from in Contents/Resources/licenses (as the other packages), signed ad hoc;
// with `sandbox`
// in PERMISSIONS the App Sandbox and the entitlements its rules need.  The same bundle as the JFLib
// repository's tools/apple.py mac_bundle.  On a Mac only (Apple's SDK, codesign).  --run starts it
// through `open` (in the logged-in session, also from SSH) and waits for it.  jfgui_MAC_IDENTITY
// names a certificate of the keychain ("Developer ID Application: NAME (TEAM)"): then the bundle is
// signed with it, the hardened runtime and a secure time stamp instead of ad hoc (sign).  dmg puts a
// bundle on a compressed disk image beside a link to /Applications (cargo jflib package --formats dmg);
// jfgui_MAC_NOTARY names a profile of `xcrun notarytool store-credentials`: then the bundle and the
// image are notarized and their tickets stapled (notarize, docs/APPLE.md AP8c).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{self, Project};
use crate::notices;
use crate::pkgmeta::{self, Meta, xml};

/// Apple Silicon and Intel Macs: a bundle holds both programs, joined by lipo (docs/INTEL_MAC.md, decision 1a)
pub(crate) const TRIPLE: &str = "aarch64-apple-darwin";
pub(crate) const X86_TRIPLE: &str = "x86_64-apple-darwin";
pub(crate) const TRIPLES: [&str; 2] = [TRIPLE, X86_TRIPLE];
/// this Mac's own (the helpers cargo-jflib builds and runs here, such as the update channel's signer)
pub(crate) const HOST_TRIPLE: &str = if cfg!(target_arch = "x86_64") { X86_TRIPLE } else { TRIPLE };
pub(crate) const MAC_MIN: &str = "13.0";
/// (ICNS type, PNG size): up to the largest res/app_*.png (an icon is never scaled up)
const ICNS: [(&[u8; 4], usize); 11] = [(b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"icp6", 64), (b"ic12", 64), (b"ic07", 128),
                                       (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)];

pub(crate) fn run_cmd(args: &[String]) -> Result<(), String> {
    let (mut run, mut rest, mut app_args) = (false, Vec::new(), Vec::new());
    let mut triples = TRIPLES.to_vec();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--run" => run = true,
            "--arch" => {
                triples = match it.next().map(String::as_str) {
                    Some("aarch64") => vec![TRIPLE],
                    Some("x86_64") => vec![X86_TRIPLE],
                    _ => return Err("--arch needs aarch64 (Apple Silicon) or x86_64 (Intel Macs)".into()),
                }
            }
            "--" => {
                app_args.extend(it.by_ref().cloned());
            }
            _ => rest.push(a.clone()),
        }
    }
    if !cfg!(target_os = "macos") {
        return Err("cargo jflib mac runs on a Mac (Apple's SDK and codesign)".into());
    }
    let o = crate::opts(&rest)?;
    let p = cargo::project(o.package.as_deref())?;
    let mut exes = Vec::new();
    for triple in triples {
        let mut cmd = cargo::command();
        cmd.args(["build", "-p", &p.package.name, "--target", triple]).env("MACOSX_DEPLOYMENT_TARGET", MAC_MIN);
        if o.release {
            cmd.arg("--release");
        }
        let built = cargo::build(&mut cmd).map_err(|e| target_hint(triple, e))?;
        exes.push(built.into_iter().filter(|a| a.package_id == p.package.id).find_map(|a| a.executable).ok_or("cargo built no program")?);
    }
    let out = p.target_dir.join("jflib-mac");
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let exe = universal(&exes, &out.join(".universal"))?;
    let app = bundle(&p, &p.package.version, &exe, &out)?;
    println!("{}", app.display());
    if run {
        let st = Command::new("open").arg("-W").arg("-n").arg(&app).arg("--args").args(&app_args).status()
            .map_err(|e| format!("open: {e}"))?;
        if !st.success() {
            return Err(format!("open {} failed", app.display()));
        }
    }
    Ok(())
}

/// a failed build for `triple`: the error, for an Intel Mac's part with the way to add its target
pub(crate) fn target_hint(triple: &str, e: String) -> String {
    if triple == X86_TRIPLE {
        format!("{e}\n(the Intel Macs' part: rustup target add {X86_TRIPLE}; cargo jflib mac --arch aarch64 builds for Apple Silicon only)")
    } else {
        e
    }
}

/// the programs of one app for several Macs as one program in dir (lipo -create; a single one as it
/// is) -> its path, named as they are
pub(crate) fn universal(exes: &[PathBuf], dir: &Path) -> Result<PathBuf, String> {
    let [first, ..] = exes else { return Err("no program to join".into()) };
    if exes.len() == 1 {
        return Ok(first.clone());
    }
    let name = first.file_name().ok_or("the program has no name")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let out = dir.join(name);
    let st = Command::new("lipo").arg("-create").arg("-output").arg(&out).args(exes).status().map_err(|e| format!("lipo: {e}"))?;
    if !st.success() {
        return Err(format!("lipo -create {} failed", out.display()));
    }
    Ok(out)
}

/// files (<relative path>, contents) below dir, with the folders they need
fn write_files(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    for (rel, data) in files {
        let to = dir.join(rel);
        if let Some(d) = to.parent() {
            fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

/// the program exe as out/NAME.app: Contents/MacOS/NAME, Info.plist, Resources/NAME.icns and
/// Resources/licenses (the fonts' and the crates' licences go with every copy), signed
pub(crate) fn bundle(p: &Project, version: &str, exe: &Path, out: &Path) -> Result<PathBuf, String> {
    let dir = &p.package.dir;
    let name = exe.file_name().and_then(|n| n.to_str()).ok_or("the program has no name")?.to_string();
    let app = out.join(format!("{name}.app"));
    let _ = fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    let macos = contents.join("MacOS");
    fs::create_dir_all(&macos).map_err(|e| format!("{}: {e}", macos.display()))?;
    fs::copy(exe, macos.join(&name)).map_err(|e| format!("{}: {e}", exe.display()))?;
    let meta = Meta::read(dir);
    let icns = icns(dir)?;
    let res = contents.join("Resources");
    write_files(&res.join("licenses"), &notices::files(p, TRIPLE)?)?;
    if let Some(i) = &icns {
        fs::create_dir_all(&res).map_err(|e| e.to_string())?;
        fs::write(res.join(format!("{name}.icns")), i).map_err(|e| e.to_string())?;
    }
    let perms = pkgmeta::permissions(dir);
    fs::write(contents.join("Info.plist"), info_plist(&meta, &name, version, icns.is_some(), &languages(dir), &usage_texts(perms.as_deref()))?)
        .map_err(|e| e.to_string())?;
    fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    let ent = entitlements(perms.as_deref());
    let ent_file = out.join(format!("{name}.entitlements"));
    if let Some(e) = &ent {
        fs::write(&ent_file, e).map_err(|e| e.to_string())?;
    }
    let signed = sign(&app, ent.as_ref().map(|_| ent_file.as_path()));
    let _ = fs::remove_file(&ent_file);
    signed?;
    Ok(app)
}

/// the certificate of jfgui_MAC_IDENTITY (None: ad hoc)
fn identity() -> Option<String> {
    std::env::var("jfgui_MAC_IDENTITY").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// sign a bundle or a disk image: ad hoc, or with jfgui_MAC_IDENTITY, the hardened runtime and a time
/// stamp (what notarization requires; a disk image gets neither runtime nor entitlements)
pub(crate) fn sign(path: &Path, entitlements: Option<&Path>) -> Result<(), String> {
    let ident = identity();
    let image = path.extension().is_some_and(|e| e == "dmg");
    let mut cmd = Command::new("codesign");
    cmd.args(["-f", "-s", ident.as_deref().unwrap_or("-")]);
    cmd.arg(if ident.is_some() { "--timestamp" } else { "--timestamp=none" });
    if ident.is_some() && !image {
        cmd.args(["--options", "runtime"]);
    }
    if let (Some(e), false) = (entitlements, image) {
        cmd.arg("--entitlements").arg(e);
    }
    let st = cmd.arg(path).status().map_err(|e| format!("codesign: {e}"))?;
    if !st.success() {
        return Err(format!("codesign {} failed", path.display()));
    }
    Ok(())
}

/// the link to /Applications the user drags the app onto
fn link_applications(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink("/Applications", dir.join("Applications")).map_err(|e| format!("the link to /Applications: {e}"));
    #[cfg(not(unix))]
    {
        let _ = dir;
        Err("a dmg is made on a Mac".to_string())
    }
}

/// the notarytool keychain profile of jfgui_MAC_NOTARY (None: no notarization)
fn notary() -> Option<String> {
    std::env::var("jfgui_MAC_NOTARY").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// notarize a bundle or disk image signed with the Developer ID: notarytool submits it (a bundle as a
/// zip) with the keychain profile of jfgui_MAC_NOTARY and waits for Apple's verdict; the ticket is
/// stapled to it.  The keychain must be open (the logged-in session, not SSH).
pub(crate) fn notarize(path: &Path) -> Result<(), String> {
    let profile = notary().ok_or("jfgui_MAC_NOTARY names no notarytool profile")?;
    if identity().is_none() {
        return Err("notarizing needs a Developer ID signature (jfgui_MAC_IDENTITY)".into());
    }
    let zip = path.with_extension("notary.zip");
    let bundle = path.extension().is_some_and(|e| e == "app");
    if bundle {
        let st = Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(path).arg(&zip).status()
            .map_err(|e| format!("ditto: {e}"))?;
        if !st.success() {
            return Err(format!("ditto: {} not packed for notarizing", path.display()));
        }
    }
    let out = Command::new("xcrun").args(["notarytool", "submit"]).arg(if bundle { zip.as_path() } else { path })
        .args(["--keychain-profile", &profile, "--wait", "--timeout", "45m", "--output-format", "json"]).output();
    if bundle {
        let _ = fs::remove_file(&zip);
    }
    let out = out.map_err(|e| format!("xcrun notarytool: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let verdict = text.find('{').and_then(|i| crate::json::parse(&text[i..]).ok());
    let (id, status) = verdict.as_ref().map(|v| (v.s("id").to_string(), v.s("status").to_string())).unwrap_or_default();
    if !id.is_empty() && status.is_empty() {
        return Err(format!("notarizing {}: no verdict from Apple within 45 minutes (the first submissions of a new account can \
                            take hours); later: xcrun notarytool wait {id} --keychain-profile {profile}, then xcrun stapler \
                            staple {} -- or package again", path.display(), path.display()));
    }
    if status != "Accepted" {
        let log = if id.is_empty() {
            String::new()
        } else {
            Command::new("xcrun").args(["notarytool", "log", &id, "--keychain-profile", &profile]).output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
        };
        return Err(format!("notarizing {}: {} {}\n{}", path.display(), if status.is_empty() { "no verdict" } else { &status },
                           String::from_utf8_lossy(&out.stderr).trim(), log.trim()));
    }
    let st = Command::new("xcrun").args(["stapler", "staple"]).arg(path).status().map_err(|e| format!("xcrun stapler: {e}"))?;
    if !st.success() {
        return Err(format!("stapler: the ticket of {} not stapled", path.display()));
    }
    println!("notarized: {} ({id})", path.display());
    Ok(())
}

/// the bundle on a compressed disk image (hdiutil, UDZO) beside a link to /Applications, signed like
/// the bundle when there is an identity; with jfgui_MAC_NOTARY as well the bundle (a copy dragged out
/// works offline) and then the image are notarized and stapled
pub(crate) fn dmg(app: &Path, out: &Path, volume: &str) -> Result<(), String> {
    let notarized = identity().is_some() && notary().is_some();
    if notary().is_some() && identity().is_none() {
        return Err("jfgui_MAC_NOTARY without jfgui_MAC_IDENTITY: only a Developer ID signature can be notarized".into());
    }
    if notarized {
        notarize(app)?;
    }
    let stage = out.with_extension("dmg-stage");
    let _ = fs::remove_dir_all(&stage);
    let dir = stage.join(volume);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let name = app.file_name().ok_or("the bundle has no name")?;
    let run = |cmd: &mut Command, what: &str| -> Result<(), String> {
        let st = cmd.status().map_err(|e| format!("{what}: {e}"))?;
        if st.success() { Ok(()) } else { Err(format!("{what} failed")) }
    };
    let made = (|| {
        run(Command::new("ditto").arg(app).arg(dir.join(name)), "ditto")?; // keeps the signature and the modes
        link_applications(&dir)?;
        let _ = fs::remove_file(out);
        run(Command::new("hdiutil").args(["create", "-volname", volume, "-srcfolder"]).arg(&dir)
            .args(["-fs", "HFS+", "-format", "UDZO", "-ov", "-quiet"]).arg(out), "hdiutil create")
    })();
    let _ = fs::remove_dir_all(&stage);
    made?;
    if identity().is_some() {
        sign(out, None)?;
    }
    if notarized {
        notarize(out)?;
    }
    Ok(())
}

/// the icon as an ICNS file of PNG entries, None without res/app_*.png
fn icns(dir: &Path) -> Result<Option<Vec<u8>>, String> {
    let largest = fs::read_dir(dir.join("res")).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix("app_")?.strip_suffix(".png")?.parse::<usize>().ok())
        .max();
    let Some(largest) = largest else { return Ok(None) };
    let mut body = Vec::new();
    for (ty, size) in ICNS.iter().filter(|(_, s)| *s <= largest) {
        let mut placeholder = false;
        let png = pkgmeta::icon(dir, *size, &mut placeholder)?;
        body.extend_from_slice(*ty);
        body.extend_from_slice(&(8 + png.len() as u32).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(8 + body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(Some(out))
}

fn string(k: &str, v: &str) -> String {
    format!("\t<key>{}</key>\n\t<string>{}</string>\n", xml(k), xml(v))
}

fn array(items: &[String]) -> String {
    let mut s = String::from("<array>");
    for i in items {
        s.push_str(&format!("<string>{}</string>", xml(i)));
    }
    s + "</array>"
}

/// the language codes of the app's catalogue (the first line of src/locales/ui.tsv or
/// locales/ui.tsv); without one the library's German and English
fn languages(dir: &Path) -> Vec<String> {
    for f in [dir.join("src/locales/ui.tsv"), dir.join("locales/ui.tsv")] {
        if let Ok(t) = fs::read_to_string(&f) {
            let langs: Vec<String> = t.lines().next().unwrap_or("").split('\t').map(str::trim).filter(|c| !c.is_empty()).map(String::from).collect();
            if !langs.is_empty() {
                return langs;
            }
            break;
        }
    }
    vec!["de".into(), "en".into()]
}

/// the system's type (UTI) of a web browser's document by its MIME type, and whether a browser
/// is its Default viewer (LSHandlerRank; the others stay Alternate)
fn web_uti(mime: &str) -> Option<(&'static str, bool)> {
    match mime {
        "text/html" => Some(("public.html", true)),
        "application/xhtml+xml" => Some(("public.xhtml", true)),
        "image/svg+xml" => Some(("public.svg-image", false)),
        "application/pdf" => Some(("com.adobe.pdf", false)),
        _ => None,
    }
}

/// Info.plist from PACKAGE (see the file header); `langs` the bundle's localizations, English its
/// development region where the app has it (the UI falls back to English, ui::i18n)
/// the text of macOS 15's local network question (an app whose PERMISSIONS name net.mdns;
/// tools/apple.py LOCAL_NETWORK_TEXT)
const LOCAL_NETWORK_TEXT: &str = "Die App findet Geräte und Dienste im lokalen Netz und bietet ihre eigenen dort an.";
/// (tools/apple.py MICROPHONE_TEXT)
const MICROPHONE_TEXT: &str = "Die App hört das Mikrofon, solange in ihr gesprochen oder aufgenommen wird.";

/// whether the app may record: no PERMISSIONS (it may do everything) or `audio.input` (the rule itself or after `ask`).
/// Its bundle then needs the text of the system's question, or macOS ends the app when it asks (tools/apple.py microphone)
fn microphone(perms: Option<&[(String, Vec<String>)]>) -> bool {
    perms.is_none_or(|p| p.iter().any(|(x, _)| x == "audio.input"))
}

/// the texts of macOS's own questions that PERMISSIONS call for (the rule itself or after `ask`): the local
/// network for net.mdns, the microphone when the app may record
fn usage_texts(perms: Option<&[(String, Vec<String>)]>) -> Vec<(&'static str, &'static str)> {
    let has = |k: &str| perms.is_some_and(|p| p.iter().any(|(x, _)| x == k));
    let mut t = Vec::new();
    if has("net.mdns") {
        t.push(("NSLocalNetworkUsageDescription", LOCAL_NETWORK_TEXT));
    }
    if microphone(perms) {
        t.push(("NSMicrophoneUsageDescription", MICROPHONE_TEXT));
    }
    t
}

fn info_plist(meta: &Meta, name: &str, version: &str, icon: bool, langs: &[String], usage: &[(&str, &str)]) -> Result<String, String> {
    let browser = pkgmeta::browser(meta)?;
    let aid = pkgmeta::app_id(meta, name)?;
    let display = meta.or("display", name);
    let version = meta.or("version", version);
    let short: String = display.chars().take(15).collect();
    let mut d = String::new();
    for (k, v) in [("CFBundleExecutable", name), ("CFBundleIdentifier", aid.as_str()), ("CFBundleName", short.as_str()),
                   ("CFBundleDisplayName", display), ("CFBundlePackageType", "APPL"), ("CFBundleInfoDictionaryVersion", "6.0"),
                   ("CFBundleShortVersionString", version), ("CFBundleVersion", version), ("LSMinimumSystemVersion", MAC_MIN),
                   ("NSPrincipalClass", "NSApplication")] {
        d.push_str(&string(k, v));
    }
    d.push_str("\t<key>NSHighResolutionCapable</key>\n\t<true/>\n\t<key>CFBundleSupportedPlatforms</key>\n\t<array><string>MacOSX</string></array>\n");
    if let Some(p) = meta.get("publisher") {
        d.push_str(&string("NSHumanReadableCopyright", p));
    }
    if let Some(first) = langs.first() {
        let region = if langs.iter().any(|l| l == "en") { "en" } else { first.as_str() };
        d.push_str(&string("CFBundleDevelopmentRegion", region));
        d.push_str(&format!("\t<key>CFBundleLocalizations</key>\n\t{}\n", array(langs)));
    }
    if icon {
        d.push_str(&string("CFBundleIconFile", name));
    }
    for (k, text) in usage {
        d.push_str(&string(k, text));
    }
    let types = pkgmeta::filetypes(meta)?;
    if !types.is_empty() {
        d.push_str("\t<key>CFBundleDocumentTypes</key>\n\t<array>\n");
        for t in &types {
            // a browser views the web documents (their system types; html: the Default viewer)
            let web = if browser && !t.own { web_uti(&t.mime) } else { None };
            let rank = match web {
                _ if t.own => "Owner",
                Some((_, true)) => "Default",
                _ => "Alternate",
            };
            let content = match web {
                _ if t.own => format!("<key>LSItemContentTypes</key>{}", array(&[format!("{aid}.{}", t.exts[0])])),
                Some((uti, _)) => format!("<key>LSItemContentTypes</key>{}", array(&[uti.to_string()])),
                None => String::new(),
            };
            d.push_str(&format!(
                "\t\t<dict><key>CFBundleTypeName</key><string>{}</string><key>CFBundleTypeRole</key><string>{}</string>\
                 <key>CFBundleTypeExtensions</key>{}<key>CFBundleTypeMIMETypes</key>{}<key>LSHandlerRank</key><string>{rank}</string>{content}</dict>\n",
                xml(&t.desc), if browser { "Viewer" } else { "Editor" }, array(&t.exts), array(std::slice::from_ref(&t.mime))));
        }
        d.push_str("\t</array>\n");
        let own: Vec<_> = types.iter().filter(|t| t.own).collect();
        if !own.is_empty() {
            d.push_str("\t<key>UTExportedTypeDeclarations</key>\n\t<array>\n");
            for t in own {
                d.push_str(&format!(
                    "\t\t<dict><key>UTTypeIdentifier</key><string>{}</string><key>UTTypeDescription</key><string>{}</string>\
                     <key>UTTypeConformsTo</key><array><string>public.data</string></array><key>UTTypeTagSpecification</key>\
                     <dict><key>public.filename-extension</key>{}<key>public.mime-type</key>{}</dict></dict>\n",
                    xml(&format!("{aid}.{}", t.exts[0])), xml(&t.desc), array(&t.exts), array(std::slice::from_ref(&t.mime))));
            }
            d.push_str("\t</array>\n");
        }
    }
    let schemes = pkgmeta::schemes(meta)?;
    if !schemes.is_empty() {
        // a browser's http and https: a URL type of their own, which macOS's list of web browsers reads
        let (web, rest): (Vec<String>, Vec<String>) = schemes.into_iter().partition(|s| browser && (s == "http" || s == "https"));
        d.push_str("\t<key>CFBundleURLTypes</key>\n\t<array>");
        if !web.is_empty() {
            d.push_str(&format!("<dict><key>CFBundleURLName</key><string>Web site URL</string><key>CFBundleTypeRole</key><string>Viewer</string>\
                                 <key>CFBundleURLSchemes</key>{}</dict>", array(&web)));
        }
        if !rest.is_empty() {
            d.push_str(&format!("<dict><key>CFBundleURLName</key><string>{}</string><key>CFBundleURLSchemes</key>{}</dict>", xml(&aid), array(&rest)));
        }
        d.push_str("</array>\n");
    }
    Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{d}</dict>\n</plist>\n"))
}

/// the App Sandbox's entitlements of PERMISSIONS -- only with `sandbox` (tools/apple.py
/// mac_entitlements has the same rules); the microphone has its own also without, for the hardened runtime, and for an
/// app without PERMISSIONS (which may record, but gets no sandbox)
fn entitlements(perms: Option<&[(String, Vec<String>)]>) -> Option<String> {
    let mic = microphone(perms);
    let perms = perms.unwrap_or(&[]);
    let has = |k: &str| perms.iter().any(|(x, _)| x == k);
    if !has("sandbox") && !mic {
        return None;
    }
    let mut keys: Vec<String> = Vec::new();
    if mic {
        keys.push("com.apple.security.device.audio-input".into());
    }
    if has("sandbox") {
        keys.push("com.apple.security.app-sandbox".into());
    }
    let (mut home_rw, mut home_ro, mut abs_rw, mut abs_ro) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let own = ["$CONFIG", "$APPDATA", "$APPCACHE", "$APPLOG", "$TEMP", "$EXE"];
    let folders = [("$DOWNLOADS", "files.downloads"), ("$PICTURES", "assets.pictures"), ("$MUSIC", "assets.music"), ("$VIDEOS", "assets.movies")];
    for (key, words) in perms.iter().filter(|_| has("sandbox")) { // (the other rules are the sandbox's)
        match key.as_str() {
            "net.connect" => keys.push("com.apple.security.network.client".into()),
            "net.listen" => keys.push("com.apple.security.network.server".into()),
            // queries go out, answers and announcements come in on port 5353
            "net.mdns" => keys.extend(["com.apple.security.network.client".into(), "com.apple.security.network.server".into()]),
            "fs.user" => keys.push("com.apple.security.files.user-selected.read-write".into()),
            "print" => keys.push("com.apple.security.print".into()),
            "location" => keys.push("com.apple.security.personal-information.location".into()),
            "fs.read" | "fs.write" | "plugins" => {
                let rw = key == "fs.write";
                for w in words {
                    // the folder above the glob
                    let base = match w.rfind('/') {
                        Some(k) if w[k + 1..].contains('*') => &w[..k],
                        _ => w.as_str(),
                    };
                    let top = base.split('/').next().unwrap_or("");
                    if own.contains(&top) {
                        continue;
                    }
                    if let Some((_, f)) = folders.iter().find(|(v, _)| *v == top) {
                        keys.push(format!("com.apple.security.{f}.read-{}", if rw { "write" } else { "only" }));
                    } else if ["$HOME", "$DOCUMENTS", "$DESKTOP"].contains(&top) {
                        let rel = base.replacen("$HOME", "", 1).replacen("$DOCUMENTS", "/Documents", 1).replacen("$DESKTOP", "/Desktop", 1);
                        (if rw { &mut home_rw } else { &mut home_ro }).push(format!("{}/", rel.trim_end_matches('/')));
                    } else if base.starts_with('/') {
                        (if rw { &mut abs_rw } else { &mut abs_ro }).push(format!("{}/", base.trim_end_matches('/')));
                    }
                }
            }
            _ => {}
        }
    }
    keys.sort();
    keys.dedup();
    let mut d = String::new();
    for k in &keys {
        // a read-only folder entitlement is dropped where the read-write one is there
        if k.ends_with(".read-only") && keys.contains(&k.replace(".read-only", ".read-write")) {
            continue;
        }
        d.push_str(&format!("\t<key>{}</key>\n\t<true/>\n", xml(k)));
    }
    for (k, mut v) in [("home-relative-path.read-write", home_rw), ("home-relative-path.read-only", home_ro),
                       ("absolute-path.read-write", abs_rw), ("absolute-path.read-only", abs_ro)] {
        if !v.is_empty() {
            v.sort();
            v.dedup();
            d.push_str(&format!("\t<key>com.apple.security.temporary-exception.files.{k}</key>\n\t{}\n", array(&v)));
        }
    }
    Some(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                  \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{d}</dict>\n</plist>\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licences_keep_their_folders() {
        let dir = std::env::temp_dir().join(format!("cargo-jflib-licences-{}", std::process::id()));
        let files = [("style-1.0.0/OFL.txt".to_string(), b"ofl".to_vec()), ("a-1.0.0/licenses/b/LICENSE".to_string(), b"b".to_vec())];
        write_files(&dir, &files).unwrap();
        assert_eq!(fs::read(dir.join("style-1.0.0").join("OFL.txt")).unwrap(), b"ofl");
        assert_eq!(fs::read(dir.join("a-1.0.0").join("licenses").join("b").join("LICENSE")).unwrap(), b"b");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plist_and_entitlements() {
        let m = Meta::read(Path::new("/nonexistent"));
        let langs = languages(Path::new("/nonexistent"));
        assert_eq!(langs, ["de", "en"]);
        let p = info_plist(&m, "hallo", "1.2.3", true, &langs, &[]).unwrap();
        assert!(p.contains("<key>CFBundleIdentifier</key>\n\t<string>org.example.hallo</string>")
            && p.contains("<key>CFBundleShortVersionString</key>\n\t<string>1.2.3</string>") && p.contains("<key>CFBundleIconFile</key>"));
        assert!(p.contains("<key>CFBundleDevelopmentRegion</key>\n\t<string>en</string>")
            && p.contains("<key>CFBundleLocalizations</key>\n\t<array><string>de</string><string>en</string></array>"));
        let fr = info_plist(&m, "hallo", "1.2.3", false, &["de".into(), "fr".into()], &[]).unwrap();
        assert!(fr.contains("<key>CFBundleDevelopmentRegion</key>\n\t<string>de</string>"));
        // the template's catalogue
        assert_eq!(languages(&Path::new(env!("CARGO_MANIFEST_DIR")).join("template")), ["de", "en"]);
        let perms = vec![("sandbox".to_string(), vec![]), ("net.connect".into(), vec!["*".into()]), ("fs.write".into(), vec!["$DOWNLOADS/**".into()]),
                         ("fs.read".into(), vec!["$HOME/Projekte/**".into(), "$TEMP/x/**".into()])];
        let e = entitlements(Some(&perms)).unwrap();
        assert!(e.contains("com.apple.security.app-sandbox") && e.contains("network.client") && e.contains("files.downloads.read-write"));
        assert!(e.contains("home-relative-path.read-only</key>\n\t<array><string>/Projekte/</string></array>") && !e.contains("$TEMP"));
        assert!(entitlements(Some(&[("net.connect".into(), vec![])])).is_none());
        // net.mdns: both network entitlements once, the local network text
        let mdns = vec![("sandbox".to_string(), vec![]), ("net.connect".into(), vec!["*".into()]), ("net.mdns".into(), vec!["query".into()])];
        let e = entitlements(Some(&mdns)).unwrap();
        assert!(e.matches("network.client").count() == 1 && e.contains("network.server"));
        assert!(usage_texts(Some(&perms)).is_empty());
        // no PERMISSIONS: the app may record, so the question's text and the entitlement, no sandbox
        assert_eq!(usage_texts(None), [("NSMicrophoneUsageDescription", MICROPHONE_TEXT)]);
        let e = entitlements(None).unwrap();
        assert!(e.contains("device.audio-input") && !e.contains("app-sandbox"));
        assert!(info_plist(&m, "hallo", "1.2.3", false, &langs, &usage_texts(Some(&mdns))).unwrap().contains("<key>NSLocalNetworkUsageDescription</key>"));
        assert!(!p.contains("UsageDescription"));
        // audio.input: its entitlement without the sandbox's, beside them with it, the text of the question
        let mic = vec![("audio.input".to_string(), vec![])];
        let e = entitlements(Some(&mic)).unwrap();
        assert!(e.contains("device.audio-input") && !e.contains("app-sandbox"));
        let both = [mic.clone(), vec![("sandbox".to_string(), vec![])]].concat();
        let e = entitlements(Some(&both)).unwrap();
        assert!(e.contains("device.audio-input") && e.contains("app-sandbox"));
        assert!(info_plist(&m, "hallo", "1.2.3", false, &langs, &usage_texts(Some(&mic))).unwrap().contains("<key>NSMicrophoneUsageDescription</key>"));
    }

    #[test]
    fn a_browser_plist() {
        let types = "html,htm|text/html|HTML-Dokument; pdf|application/pdf|PDF-Dokument";
        let m = Meta(vec![("schemes".into(), "http https narsil".into()), ("filetypes".into(), types.into()), ("browser".into(), "1".into())]);
        let p = info_plist(&m, "netz", "1.0.0", false, &[], &[]).unwrap();
        assert!(p.contains("<dict><key>CFBundleURLName</key><string>Web site URL</string><key>CFBundleTypeRole</key><string>Viewer</string>\
                            <key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array></dict>"), "{p}");
        assert!(p.contains("<key>CFBundleURLSchemes</key><array><string>narsil</string></array>"), "{p}");
        assert!(p.contains("<string>Viewer</string><key>CFBundleTypeExtensions</key><array><string>html</string><string>htm</string></array>\
                            <key>CFBundleTypeMIMETypes</key><array><string>text/html</string></array><key>LSHandlerRank</key><string>Default</string>\
                            <key>LSItemContentTypes</key><array><string>public.html</string></array>"), "{p}");
        assert!(p.contains("<key>LSHandlerRank</key><string>Alternate</string><key>LSItemContentTypes</key><array><string>com.adobe.pdf</string></array>"), "{p}");
        // without browser=1: one URL type, editors, no system types
        let m = Meta(vec![("schemes".into(), "http https".into()), ("filetypes".into(), types.into())]);
        let p = info_plist(&m, "netz", "1.0.0", false, &[], &[]).unwrap();
        assert!(!p.contains("Web site URL") && !p.contains("public.html") && p.contains("<string>Editor</string>"), "{p}");
    }
}
