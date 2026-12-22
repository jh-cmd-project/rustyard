//! The Linux launcher of an app Rustyard unpacked. Its icon and menu
//! categories come from the files the app itself ships for desktops.

use crate::archive::Extracted;
use std::fs;
use std::path::{Path, PathBuf};

/// The launcher for `program`, one of `files`, which were unpacked in `dir`.
pub(super) fn text(name: &str, dir: &Path, program: &Path, files: &[Extracted]) -> String {
    let exec = escape(&dir.join(program)).replace('"', "\\\"");
    let mut text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{exec}\"\nTerminal=false\nComment=Installed by Rustyard\n",
        name.replace(['\n', '\r'], " ")
    );
    let shipped = shipped_entry(dir, program, files);
    let icon_name = shipped.as_deref().and_then(|t| value(t, "Icon")).map(icon_name);
    if let Some(icon) = icon(files, icon_name) {
        text += &format!("Icon={}\n", escape(&dir.join(icon)));
    }
    let categories = shipped.as_deref().and_then(|t| value(t, "Categories")).map(categories);
    if let Some(categories) = categories.filter(|c| !c.is_empty()) {
        text += &format!("Categories={categories}\n");
    }
    text
}

fn escape(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

/// The app's own `.desktop` file: the one that starts `program`, or the only
/// one there is.
fn shipped_entry(dir: &Path, program: &Path, files: &[Extracted]) -> Option<String> {
    let mut entries: Vec<String> = files
        .iter()
        .filter(|f| f.path.extension().is_some_and(|x| x == "desktop"))
        .filter(|f| f.path.parent().is_some_and(|p| p.ends_with("share/applications")))
        .filter_map(|f| fs::read_to_string(dir.join(&f.path)).ok())
        .collect();
    let program = program.file_name()?.to_str()?;
    let starts_it = |t: &String| value(t, "Exec").and_then(started) == Some(program);
    match entries.iter().position(starts_it) {
        Some(i) => Some(entries.swap_remove(i)),
        None if entries.len() == 1 => entries.pop(),
        None => None,
    }
}

/// The untranslated value of `key` in the main group of a `.desktop` file.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| l.split_once('='))
        .find_map(|(k, v)| (k.trim_end() == key).then(|| v.trim_start()))
        .filter(|v| !v.is_empty())
}

/// The file name of the program an `Exec` value starts.
fn started(exec: &str) -> Option<&str> {
    let program = match exec.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => exec.split_whitespace().next(),
    };
    program?.rsplit('/').next()
}

/// `Icon` holds a name without an extension, or the path of a file.
fn icon_name(icon: &str) -> &str {
    let name = icon.rsplit('/').next().unwrap_or(icon);
    [".png", ".svg"]
        .iter()
        .find_map(|x| name.strip_suffix(x))
        .unwrap_or(name)
}

/// The best application icon in an unpacked `icons/hicolor` theme: the
/// largest PNG, which every desktop can show, or else an SVG. Without a
/// `name` to look for, only when all the icons there are of one name.
fn icon(files: &[Extracted], name: Option<&str>) -> Option<PathBuf> {
    let icons: Vec<_> = files.iter().filter_map(|f| theme_icon(&f.path)).collect();
    let name = name.or_else(|| {
        let first = icons.first()?.0;
        icons.iter().all(|(n, ..)| *n == first).then_some(first)
    })?;
    icons
        .into_iter()
        .filter(|(n, ..)| *n == name)
        .max_by_key(|(_, size, _)| *size)
        .map(|(.., path)| path.to_path_buf())
}

/// The name and size of `…/icons/hicolor/<size>/apps/<name>.<png or svg>`. An
/// SVG counts as size 0.
fn theme_icon(path: &Path) -> Option<(&str, u32, &Path)> {
    let apps = path.parent().filter(|p| p.ends_with("apps"))?;
    let size_dir = apps.parent()?;
    if !size_dir.parent()?.ends_with("icons/hicolor") {
        return None;
    }
    let size_dir = size_dir.file_name()?.to_str()?;
    let name = path.file_stem()?.to_str()?;
    match path.extension()?.to_str()? {
        "png" => Some((name, size_dir.split('x').next()?.parse().ok()?, path)),
        "svg" if size_dir != "symbolic" => Some((name, 0, path)),
        _ => None,
    }
}

/// `list` without anything that cannot be part of a category's name.
fn categories(list: &str) -> String {
    list.split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty() && c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(|c| format!("{c};"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(files: &[&str]) -> Vec<Extracted> {
        files
            .iter()
            .map(|f| Extracted {
                path: f.into(),
                executable: false,
            })
            .collect()
    }

    fn icon_of(files: &[&str], name: Option<&str>) -> Option<PathBuf> {
        icon(&paths(files), name)
    }

    #[test]
    fn the_largest_png_wins_and_an_svg_is_the_fallback() {
        let svg = "t/share/icons/hicolor/scalable/apps/org.a.tool.svg";
        let small = "t/share/icons/hicolor/48x48/apps/org.a.tool.png";
        let large = "t/share/icons/hicolor/256x256/apps/org.a.tool.png";
        assert_eq!(icon_of(&[large, svg, small], None), Some(large.into()));
        assert_eq!(icon_of(&[svg], Some("org.a.tool")), Some(svg.into()));
    }

    #[test]
    fn an_icon_that_may_not_be_the_apps_is_left_out() {
        let (a, b) = (
            "share/icons/hicolor/48x48/apps/a.png",
            "share/icons/hicolor/48x48/apps/b.png",
        );
        assert_eq!(icon_of(&[a, b], None), None);
        assert_eq!(icon_of(&[a, b], Some("b")), Some(b.into()));
        assert_eq!(icon_of(&[a], Some("c")), None);
        for other in [
            "docs/a.png",
            "share/icons/hicolor/48x48/mimetypes/a.png",
            "share/icons/hicolor/symbolic/apps/a-symbolic.svg",
        ] {
            assert_eq!(icon_of(&[other], None), None, "{other}");
        }
    }

    #[test]
    fn values_come_from_the_main_group_untranslated() {
        let text =
            "# x\n[Desktop Entry]\r\nIcon[de]=nein\r\nIcon = tool\r\nCategories=\n[Desktop Action new]\nExec=other\n";
        assert_eq!(value(text, "Icon"), Some("tool"));
        assert_eq!(value(text, "Categories"), None);
        assert_eq!(value(text, "Exec"), None);
    }

    #[test]
    fn exec_icon_and_categories_are_read_in_every_form() {
        for exec in ["tool %F", "/usr/bin/tool", "\"/opt/my app/tool\" --new"] {
            assert_eq!(started(exec), Some("tool"), "{exec}");
        }
        for icon in ["org.a.tool", "org.a.tool.png", "/usr/share/pixmaps/org.a.tool.svg"] {
            assert_eq!(icon_name(icon), "org.a.tool", "{icon}");
        }
        assert_eq!(categories("Office; X-Tool;;a b;é"), "Office;X-Tool;");
    }
}
