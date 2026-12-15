//! The applets' guides beside the browser simulator's page (journal/D-064,
//! R3).
//!
//! Each applet's user guide (`crates/oc-core/src/apps/<name>/README.md`,
//! journal/D-063) is rendered to HTML under `sim/guides/<name>/`, with the
//! images it shows, so the page shows the guide of the applet on screen
//! from the same commit as the module it runs, offline. The page learns the
//! applet from the module, as an index of `AppId::ALL`; `index.json` maps
//! each index to its guide, so no applet name is copied into JavaScript.
//!
//! A guide is found by the name in its title (`` # `TONE` — … ``), the
//! name the app menu shows. A guide may link to a companion page, another
//! Markdown file beside it (`PATTERNS.md`): it is rendered as
//! `<name>.html` beside the guide's page, and its link back to `README.md`
//! leads to the guide. The build fails rather than ship a page that would
//! show nothing or a broken link: an applet without a guide, a guide that
//! names no applet or one another guide names, a relative link to a file
//! the page does not serve.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use oc_core::apps::AppId;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd, html};

use crate::web::fingerprint;

/// The guides' directory, under `dist/web/sim/`.
pub(crate) const GUIDES_DIR: &str = "guides";

/// The applets' directories, relative to the workspace root.
const APPS_DIR: &str = "crates/oc-core/src/apps";

/// An applet's guide, in its directory.
const GUIDE: &str = "README.md";

/// The guides' style sheet, in the workspace.
const STYLE_SOURCE: &str = "web/sim/guides/guide.css";

/// The guides' style sheet, under `guides/`.
const STYLE: &str = "guide.css";

/// The map from an applet's index to its guide, and where the list of
/// guides is, which the page shows while the app menu is open.
const MAP: &str = "index.json";

/// Each guide's page, and the list of them, in its directory.
const PAGE: &str = "index.html";

/// One applet's guide, as found in its directory.
#[derive(Debug)]
struct Guide {
    /// The applet it describes.
    app: AppId,
    /// Its directory under `apps/`, and under `guides/`.
    dir: String,
    /// Its Markdown text.
    text: String,
}

/// A guide's title: the applet's name in backquotes, then what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Title<'a> {
    /// The name the app menu shows.
    name: &'a str,
    /// The rest of the title, after its dash; empty when there is none.
    about: &'a str,
}

/// A guide rendered: its HTML body and the files beside it that it shows.
#[derive(Debug, Default)]
struct Rendered {
    /// The body, without the document around it.
    body: String,
    /// Files of the guide's directory the body shows, by name.
    assets: Vec<String>,
    /// Companion pages of the guide's directory the body links to, by the
    /// name of their Markdown file.
    companions: Vec<String>,
}

/// Renders every applet's guide into `out` (`dist/web/sim/guides/`), from
/// the workspace at `root`; returns how many.
pub(crate) fn build(root: &Path, out: &Path) -> Result<usize> {
    let apps = root.join(APPS_DIR);
    let guides = find(&apps)?;
    let dirs: Vec<&str> = guides.iter().map(|guide| guide.dir.as_str()).collect();
    fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;

    let style_path = root.join(STYLE_SOURCE);
    let style =
        fs::read(&style_path).with_context(|| format!("cannot read {}", style_path.display()))?;
    let style_version = fingerprint(&style);
    write(&out.join(STYLE), &style)?;

    let mut entries = Vec::new();
    let mut list = String::new();
    for guide in &guides {
        let here = apps.join(&guide.dir);
        let rendered = render(&guide.text, &dirs, &here)
            .with_context(|| format!("{}", here.join(GUIDE).display()))?;
        let target = out.join(&guide.dir);
        fs::create_dir_all(&target)
            .with_context(|| format!("cannot create {}", target.display()))?;
        copy_assets(&rendered.assets, &here, &target)?;
        let name = guide.app.name();
        companions(
            &rendered.companions,
            &dirs,
            &here,
            &target,
            name,
            &style_version,
        )?;
        let page = document(
            &format!("{name}: the guide"),
            &format!("../{STYLE}?v={style_version}"),
            &rendered.body,
        );
        let path = format!("{}/?v={}", guide.dir, fingerprint(page.as_bytes()));
        write(&target.join(PAGE), page.as_bytes())?;

        let about = title(&guide.text).map_or("", |title| title.about);
        let _ = writeln!(
            list,
            r#"<li><a href="{path}"><code>{}</code></a> <span class="about">{}</span></li>"#,
            escape(name),
            escape(about)
        );
        entries.push(serde_json::json!({
            "app": guide.app.index(),
            "name": name,
            "path": path,
        }));
    }

    let index = document(
        "The applets' guides",
        &format!("{STYLE}?v={style_version}"),
        &format!(
            "<h1>The applets' guides</h1>\n<p>Once the module runs, the guide of the applet on \
             screen shows here, and this list while the app menu is open. Every applet's:</p>\n\
             <ul class=\"list\">\n{list}</ul>\n"
        ),
    );
    write(&out.join(PAGE), index.as_bytes())?;
    let list = format!("./?v={}", fingerprint(index.as_bytes()));
    let map =
        serde_json::to_string_pretty(&serde_json::json!({ "list": list, "guides": entries }))?;
    write(&out.join(MAP), map.as_bytes())?;
    Ok(guides.len())
}

/// Copies the files `assets` of the directory `here` into `target`.
fn copy_assets(assets: &[String], here: &Path, target: &Path) -> Result<()> {
    for asset in assets {
        let from = here.join(asset);
        fs::copy(&from, target.join(asset))
            .with_context(|| format!("cannot copy {}", from.display()))?;
    }
    Ok(())
}

/// Renders the companion pages `first` of applet `name`'s guide, and those
/// they link to in turn, from `here` into `target`.
fn companions(
    first: &[String],
    dirs: &[&str],
    here: &Path,
    target: &Path,
    name: &str,
    style_version: impl std::fmt::Display,
) -> Result<()> {
    let mut todo = first.to_vec();
    let mut done: Vec<String> = Vec::new();
    while let Some(file) = todo.pop() {
        if done.contains(&file) {
            continue;
        }
        let page_name = companion_page(&file);
        if page_name == PAGE || done.iter().any(|other| companion_page(other) == page_name) {
            bail!(
                "{}: its page, {page_name}, would replace another page of the guide",
                here.join(&file).display()
            );
        }
        let path = here.join(&file);
        let text =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let rendered = render(&text, dirs, here).with_context(|| format!("{}", path.display()))?;
        copy_assets(&rendered.assets, here, target)?;
        todo.extend(rendered.companions);
        // What its title says after the applet's name, or the title whole.
        let heading = match title(&text) {
            Some(title) if !title.about.is_empty() => title.about.to_owned(),
            _ => text
                .lines()
                .next()
                .and_then(|line| line.strip_prefix("# "))
                .map_or(file.clone(), |line| line.replace('`', "")),
        };
        let page = document(
            &format!("{name}: {heading}"),
            &format!("../{STYLE}?v={style_version}"),
            &rendered.body,
        );
        write(&target.join(page_name), page.as_bytes())?;
        done.push(file);
    }
    Ok(())
}

/// The page a companion's Markdown file `file` is rendered to:
/// `PATTERNS.md` gives `patterns.html`.
fn companion_page(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(file);
    format!("{}.html", stem.to_lowercase())
}

/// Writes `bytes` to `path`, saying where when it cannot.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

/// A guide's title, from its first line: `` # `TONE` — a test tone ``.
fn title(text: &str) -> Option<Title<'_>> {
    let line = text.lines().next()?.strip_prefix("# `")?;
    let (name, rest) = line.split_once('`')?;
    let about = rest.trim();
    let about = about.strip_prefix('—').map_or(about, str::trim_start);
    Some(Title { name, about })
}

/// The name a guide's title gives, between the backquotes of its first
/// line.
fn title_name(text: &str) -> Option<&str> {
    title(text).map(|title| title.name)
}

/// The guide of every applet of `AppId::ALL`, in its order, from the
/// directories under `apps`. A directory without a guide (`common`) holds
/// no applet.
fn find(apps: &Path) -> Result<Vec<Guide>> {
    let mut entries = fs::read_dir(apps)
        .with_context(|| format!("cannot read {}", apps.display()))?
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);

    let mut found: BTreeMap<usize, Guide> = BTreeMap::new();
    for entry in entries {
        let path = entry.path().join(GUIDE);
        if !entry.file_type()?.is_dir() || !path.is_file() {
            continue;
        }
        let text =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let Some(name) = title_name(&text) else {
            bail!(
                "{}: its title does not name its applet (`# `NAME` — …`)",
                path.display()
            );
        };
        let Some(app) = AppId::ALL.into_iter().find(|app| app.name() == name) else {
            bail!("{}: no applet is named {name}", path.display());
        };
        let Ok(dir) = entry.file_name().into_string() else {
            bail!("{}: a directory name that is not UTF-8", path.display());
        };
        if let Some(other) = found.insert(app.index(), Guide { app, dir, text }) {
            bail!(
                "{} has two guides: `{}` and {}",
                app.name(),
                other.dir,
                path.display()
            );
        }
    }

    let missing: Vec<&str> = AppId::ALL
        .into_iter()
        .filter(|app| !found.contains_key(&app.index()))
        .map(AppId::name)
        .collect();
    if !missing.is_empty() {
        bail!(
            "no guide under {} names {}",
            apps.display(),
            missing.join(", ")
        );
    }
    Ok(found.into_values().collect())
}

/// `text` rendered to HTML: its links to other guides pointed at their
/// pages, its images kept beside it, an address opened outside the panel.
/// `dirs` are the guides' directories; `here` is this guide's, where its
/// images lie.
fn render(text: &str, dirs: &[&str], here: &Path) -> Result<Rendered> {
    let mut assets = Vec::new();
    let mut companions = Vec::new();
    let mut events = Vec::new();
    // Whether each link open is to an address, which ends with raw HTML.
    let mut links = Vec::new();
    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
        let event = match event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                if link_type == LinkType::Email || is_address(&dest_url) {
                    // Another site refuses to show in the panel's frame:
                    // opened in a tab of its own.
                    let href = if link_type == LinkType::Email {
                        format!("mailto:{dest_url}")
                    } else {
                        dest_url.to_string()
                    };
                    links.push(true);
                    Event::InlineHtml(
                        format!(
                            r#"<a href="{}" target="_blank" rel="noopener">"#,
                            escape(&href)
                        )
                        .into(),
                    )
                } else {
                    links.push(false);
                    let dest_url = link(&dest_url, dirs, here, &mut companions)?.into();
                    Event::Start(Tag::Link {
                        link_type,
                        dest_url,
                        title,
                        id,
                    })
                }
            }
            Event::End(TagEnd::Link) => {
                if links.pop() == Some(true) {
                    Event::InlineHtml("</a>".into())
                } else {
                    Event::End(TagEnd::Link)
                }
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                if !is_address(&dest_url) {
                    image(&dest_url, here, &mut assets)?;
                }
                Event::Start(Tag::Image {
                    link_type,
                    dest_url,
                    title,
                    id,
                })
            }
            other => other,
        };
        events.push(event);
    }
    let mut body = String::new();
    html::push_html(&mut body, events.into_iter());
    Ok(Rendered {
        body,
        assets,
        companions,
    })
}

/// Whether `dest` is an address on another site, rather than a path.
fn is_address(dest: &str) -> bool {
    dest.contains("://") || dest.starts_with("mailto:")
}

/// Where a link of a guide points once rendered: another applet's guide
/// (`../melody/README.md` becomes `../melody/`); from a companion page, its
/// own guide (`README.md` becomes `./`); a companion page beside it
/// (`PATTERNS.md` becomes `patterns.html`), recorded in `companions`.
/// Anything else is a file the page does not serve, and an anchor a place
/// it does not mark: the renderer gives headings no identifier, where
/// GitHub does, so a link that works there would lead nowhere here.
fn link(dest: &str, dirs: &[&str], here: &Path, companions: &mut Vec<String>) -> Result<String> {
    if let Some(dir) = dest
        .strip_prefix("../")
        .and_then(|rest| rest.strip_suffix(&format!("/{GUIDE}")))
        && dirs.contains(&dir)
    {
        return Ok(format!("../{dir}/"));
    }
    if dest == GUIDE {
        return Ok("./".to_owned());
    }
    let plain = !dest.contains(['/', '\\', '#', '?']);
    let markdown = Path::new(dest)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
    if plain && markdown && here.join(dest).is_file() {
        if !companions.iter().any(|known| known == dest) {
            companions.push(dest.to_owned());
        }
        // Versioned by its source, as the guides' paths are by their page,
        // so that a page republished with only its companion changed does
        // not show the companion its browser kept.
        let source = here.join(dest);
        let bytes =
            fs::read(&source).with_context(|| format!("cannot read {}", source.display()))?;
        return Ok(format!(
            "{}?v={}",
            companion_page(dest),
            fingerprint(&bytes)
        ));
    }
    bail!(
        "a link to {dest}, which the page does not serve: a guide links to another applet's \
         guide (`../<name>/{GUIDE}`, no anchor), to a Markdown page beside it, or to an address"
    )
}

/// Records the image `dest` of a guide, a file beside it, to be copied
/// beside its page; refuses any other path.
fn image(dest: &str, here: &Path, assets: &mut Vec<String>) -> Result<()> {
    let plain = !dest.is_empty() && !dest.contains(['/', '\\', '#', '?']);
    if !plain || !here.join(dest).is_file() {
        bail!("an image at {dest}, which the page does not serve: a guide shows a file beside it");
    }
    if !assets.iter().any(|asset| asset == dest) {
        assets.push(dest.to_owned());
    }
    Ok(())
}

/// A whole page around `body`, styled by the sheet at `style`.
fn document(title: &str, style: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  \
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  \
         <title>{}</title>\n  <link rel=\"stylesheet\" href=\"{}\">\n</head>\n<body>\n<main>\n\
         {body}</main>\n</body>\n</html>\n",
        escape(title),
        escape(style)
    )
}

/// `text` safe inside an element or an attribute's double quotes.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths;

    fn apps() -> std::path::PathBuf {
        paths::workspace_root().join(APPS_DIR)
    }

    /// A directory of this test's own, emptied first.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("oc-guides-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_title_says_what_the_applet_is() {
        assert_eq!(
            title("# `TONE` — a test tone\n"),
            Some(Title {
                name: "TONE",
                about: "a test tone"
            })
        );
        assert_eq!(
            title("# `ACIDITY`\n"),
            Some(Title {
                name: "ACIDITY",
                about: ""
            })
        );
    }

    #[test]
    fn a_title_names_its_applet() {
        assert_eq!(title_name("# `TONE` — a test tone\n\nText."), Some("TONE"));
        assert_eq!(title_name("# `GFX DEMO`\n"), Some("GFX DEMO"));
        assert_eq!(title_name("# TONE\n"), None);
        assert_eq!(title_name("Text first.\n# `TONE`\n"), None);
    }

    /// Every applet the image runs has its guide, found by its title, in
    /// the order of `AppId::ALL`: the index the module reports.
    #[test]
    fn every_applet_has_a_guide() {
        let guides = find(&apps()).unwrap();
        let found: Vec<AppId> = guides.iter().map(|guide| guide.app).collect();
        assert_eq!(found, AppId::ALL);
        let tone = &guides[AppId::Tone.index()];
        assert_eq!(tone.dir, "tone");
    }

    #[test]
    fn a_guide_naming_no_applet_is_refused() {
        let dir = scratch("stranger");
        for app in AppId::ALL {
            let path = dir.join(app.name().to_lowercase().replace(' ', "_"));
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join(GUIDE), format!("# `{}`\n", app.name())).unwrap();
        }
        assert!(find(&dir).is_ok());
        fs::create_dir_all(dir.join("stranger")).unwrap();
        fs::write(dir.join("stranger").join(GUIDE), "# `STRANGER`\n").unwrap();
        let error = find(&dir).unwrap_err().to_string();
        assert!(error.contains("STRANGER"), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_applet_without_a_guide_is_refused() {
        let dir = scratch("missing");
        fs::create_dir_all(dir.join("tone")).unwrap();
        fs::write(dir.join("tone").join(GUIDE), "# `TONE`\n").unwrap();
        let error = find(&dir).unwrap_err().to_string();
        assert!(error.contains("DIAGNOSTIC"), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_table_renders_as_a_table() {
        let text = "| Port | Jack |\n|---|---|\n| `SIN` | A |\n";
        let rendered = render(text, &[], Path::new(".")).unwrap();
        assert!(rendered.body.contains("<table>"), "{}", rendered.body);
        assert!(
            rendered.body.contains("<code>SIN</code>"),
            "{}",
            rendered.body
        );
    }

    #[test]
    fn a_link_to_another_guide_points_at_its_page() {
        let text = "See [the melody](../melody/README.md), [Rack](https://vcvrack.com), <a@b.c>.";
        let rendered = render(text, &["melody"], Path::new(".")).unwrap();
        assert!(
            rendered.body.contains(r#"href="mailto:a@b.c""#),
            "{}",
            rendered.body
        );
        assert!(
            rendered.body.contains(r#"href="../melody/""#),
            "{}",
            rendered.body
        );
        assert!(
            rendered.body.contains(r#"href="https://vcvrack.com""#),
            "{}",
            rendered.body
        );
    }

    #[test]
    fn a_link_the_page_does_not_serve_is_refused() {
        for link in [
            "../../engine.rs",
            "../tone/mod.rs",
            "../absent/README.md",
            "absent.png",
            "#settings",
            "../tone/README.md#settings",
        ] {
            let text = format!("[there]({link})");
            assert!(render(&text, &["tone"], Path::new(".")).is_err(), "{link}");
        }
        let here = apps().join("entropic");
        for image in ["../tone/pink.png", "absent.png", "mod.rs#x"] {
            let text = format!("![there]({image})");
            assert!(render(&text, &[], &here).is_err(), "{image}");
        }
    }

    #[test]
    fn a_companion_beside_the_guide_gets_a_page() {
        let here = apps().join("catalyst");
        let text = "Every [pattern](PATTERNS.md), [again](PATTERNS.md); [the guide](README.md).";
        let rendered = render(text, &[], &here).unwrap();
        assert_eq!(rendered.companions, ["PATTERNS.md"]);
        assert!(
            rendered.body.contains(r#"href="patterns.html?v="#),
            "{}",
            rendered.body
        );
        assert!(rendered.body.contains(r#"href="./""#), "{}", rendered.body);
        for link in [
            "ABSENT.md",
            "PATTERNS.md#numeric",
            "../tone/PATTERNS.md",
            "mod.rs",
        ] {
            let text = format!("[there]({link})");
            assert!(render(&text, &[], &here).is_err(), "{link}");
        }
    }

    #[test]
    fn a_companion_named_index_is_refused() {
        let here = scratch("index");
        fs::write(here.join("INDEX.md"), "# `TONE` — a page\n").unwrap();
        let out = here.join("out");
        let error = companions(&["INDEX.md".to_owned()], &[], &here, &out, "TONE", "v")
            .unwrap_err()
            .to_string();
        assert!(error.contains("index.html"), "{error}");
        fs::remove_dir_all(&here).unwrap();
    }

    #[test]
    fn an_image_beside_the_guide_is_kept() {
        let here = apps().join("entropic");
        let text = fs::read_to_string(here.join(GUIDE)).unwrap();
        let rendered = render(&text, &[], &here).unwrap();
        assert_eq!(rendered.assets, ["pink.png"]);
        assert!(
            rendered.body.contains(r#"src="pink.png""#),
            "{}",
            rendered.body
        );
    }

    /// The page's map and every guide's page, its images beside it.
    #[test]
    fn the_guides_are_built_with_their_map() {
        let out = scratch("build");
        let count = build(paths::workspace_root(), &out).unwrap();
        assert_eq!(count, AppId::ALL.len());

        let map: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(out.join(MAP)).unwrap()).unwrap();
        let guides = map["guides"].as_array().unwrap();
        assert_eq!(guides.len(), AppId::ALL.len());
        for (app, entry) in AppId::ALL.iter().zip(guides) {
            assert_eq!(entry["app"], app.index());
            assert_eq!(entry["name"], app.name());
            let path = entry["path"].as_str().unwrap();
            let dir = path.split('/').next().unwrap();
            let page = fs::read_to_string(out.join(dir).join("index.html")).unwrap();
            assert!(page.starts_with("<!doctype html>"), "{dir}");
        }
        assert!(out.join("entropic").join("pink.png").is_file());
        let patterns = fs::read_to_string(out.join("catalyst").join("patterns.html")).unwrap();
        assert!(
            patterns.contains("<title>CATALYST: the patterns"),
            "the companion's page"
        );
        assert!(
            patterns.contains(r#"href="./""#),
            "its link back to the guide"
        );
        assert!(out.join("index.html").is_file());
        let list = map["list"].as_str().unwrap();
        assert!(list.starts_with("./?v="), "{list}");
        fs::remove_dir_all(&out).unwrap();
    }
}
