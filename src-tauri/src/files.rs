//! Reading the files an import names. The page supplies the paths, so they are treated as untrusted: expected
//! types only, regular files only, size-capped. The checks are made on the real file, so a link named notes.md
//! can't point at some other kind of file.

use std::path::{Path, PathBuf};

use serde::Serialize;

const IMPORT_EXTENSIONS: [&str; 3] = ["md", "markdown", "txt"];
const MAX_IMPORT_BYTES: u64 = 5 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 15 * 1024 * 1024;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub mime_type: &'static str,
}

/// Cleans up a typed path: surrounding quotes, shell-escaped spaces and a leading ~.
fn normalize_path(typed: &str) -> PathBuf {
    let trimmed = typed.trim();
    let trimmed = trimmed.strip_prefix(['"', '\'']).unwrap_or(trimmed);
    let trimmed = trimmed.strip_suffix(['"', '\'']).unwrap_or(trimmed);
    let cleaned = trimmed.replace("\\ ", " ");
    match (cleaned.strip_prefix('~'), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest.trim_start_matches('/')),
        _ => PathBuf::from(cleaned),
    }
}

/// True when `file` lies inside `folder` (both absolute, with links resolved).
fn is_inside_folder(file: &Path, folder: &Path) -> bool {
    file != folder && file.starts_with(folder)
}

fn extension(file: &Path) -> String {
    file.extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn real_file(path: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(path).map_err(|error| format!("Could not open {}: {error}", path.display()))
}

fn check_size(file: &Path, limit: u64, too_large: &str) -> Result<(), String> {
    let info = std::fs::metadata(file).map_err(|error| error.to_string())?;
    if !info.is_file() {
        return Err("Not a regular file".into());
    }
    if info.len() > limit {
        return Err(too_large.into());
    }
    Ok(())
}

/// A markdown (or text) file's contents.
pub fn read_markdown(typed: &str) -> Result<String, String> {
    let file = real_file(&normalize_path(typed))?;
    if !IMPORT_EXTENSIONS.contains(&extension(&file).as_str()) {
        return Err("Only .md, .markdown and .txt files can be imported.".into());
    }
    check_size(&file, MAX_IMPORT_BYTES, "File is too large")?;
    let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A picture named inside a markdown file. It must sit beside the file or below it, so a file someone else wrote
/// can't make the app read pictures from elsewhere on the disk.
pub fn read_picture(markdown_path: &str, image_path: &str) -> Result<Picture, String> {
    let markdown = real_file(&normalize_path(markdown_path))?;
    let folder = markdown.parent().ok_or("Invalid path")?;
    // `join` keeps an absolute second path as it is.
    let file = real_file(&folder.join(normalize_path(image_path)))?;
    let mime_type = match extension(&file).as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return Err("Only .jpg, .png, .gif and .webp pictures can be imported.".into()),
    };
    if !is_inside_folder(&file, folder) {
        return Err("The picture must be in the same folder as the file, or inside it.".into());
    }
    check_size(&file, MAX_IMAGE_BYTES, "That picture is too large (over 15 MB).")?;
    let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
    Ok(Picture { bytes, mime_type })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_files_in_the_folder_or_below_it() {
        let folder = Path::new("/notes");
        assert!(is_inside_folder(Path::new("/notes/a.png"), folder));
        assert!(is_inside_folder(Path::new("/notes/pictures/a.png"), folder));
        assert!(!is_inside_folder(Path::new("/other/a.png"), folder));
        assert!(!is_inside_folder(Path::new("/notes-old/a.png"), folder));
        assert!(!is_inside_folder(folder, folder));
    }

    #[test]
    fn cleans_up_typed_paths() {
        assert_eq!(normalize_path("  \"/tmp/a b.md\"  "), PathBuf::from("/tmp/a b.md"));
        assert_eq!(normalize_path("'/tmp/a.md'"), PathBuf::from("/tmp/a.md"));
        assert_eq!(normalize_path("/Users/me/Obsidian\\ Vault/Exam.md"), PathBuf::from("/Users/me/Obsidian Vault/Exam.md"));
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(normalize_path("~/Documents/exam.md"), home.join("Documents/exam.md"));
    }

    #[test]
    fn reads_markdown_and_pictures_but_refuses_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let inside = folder.path().join("exam");
        std::fs::create_dir(&inside).unwrap();
        let markdown = inside.join("exam.md");
        std::fs::write(&markdown, "# Exam").unwrap();
        std::fs::write(inside.join("a.png"), [1, 2, 3]).unwrap();
        std::fs::write(folder.path().join("outside.png"), [1]).unwrap();
        std::fs::write(inside.join("secret.key"), "x").unwrap();
        std::os::unix::fs::symlink(inside.join("secret.key"), inside.join("sneaky.md")).unwrap();
        let markdown = markdown.to_str().unwrap();

        assert_eq!(read_markdown(markdown).unwrap(), "# Exam");
        assert!(read_markdown(inside.join("sneaky.md").to_str().unwrap()).unwrap_err().contains("Only .md"));
        assert_eq!(read_picture(markdown, "a.png").unwrap().mime_type, "image/png");
        assert!(read_picture(markdown, "../outside.png").unwrap_err().contains("same folder"));
        assert!(read_picture(markdown, "secret.key").unwrap_err().contains("pictures can be imported"));
    }
}
