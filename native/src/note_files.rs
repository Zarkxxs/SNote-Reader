use crate::engine::Result;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn filename(current: &str, value: &str) -> Result<String> {
    let ext = Path::new(current)
        .extension()
        .and_then(|v| v.to_str())
        .ok_or("Missing note extension")?;
    let value = value.trim();
    let stem = value
        .strip_suffix(&format!(".{ext}"))
        .unwrap_or(value)
        .trim();
    if stem.is_empty()
        || stem.ends_with('.')
        || stem
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return Err("Enter a valid note name without path separators.".into());
    }
    Ok(format!("{stem}.{ext}"))
}
fn companion(p: &Path) -> PathBuf {
    let mut name = p.as_os_str().to_owned();
    name.push(".ink.json");
    name.into()
}
fn move_one(source: &Path, dest: &Path) -> io::Result<()> {
    // Linking first prevents a rename from silently overwriting another note.
    fs::hard_link(source, dest)?;
    if let Err(e) = fs::remove_file(source) {
        let _ = fs::remove_file(dest);
        return Err(e);
    }
    Ok(())
}
pub fn relocate(source: &Path, dest: &Path) -> Result<()> {
    if !source.symlink_metadata()?.is_file() {
        return Err("Choose a regular note file.".into());
    }
    if source == dest {
        return Ok(());
    }
    let layer = companion(source);
    let next = companion(dest);
    if dest.try_exists()? || next.try_exists()? {
        return Err("That name is already in use.".into());
    }
    let paired = layer.try_exists()?;
    if paired {
        if !layer.symlink_metadata()?.is_file() {
            return Err("Cannot move this handwriting file.".into());
        }
        move_one(&layer, &next)?;
    }
    if let Err(e) = move_one(source, dest) {
        if paired {
            move_one(&next, &layer)?;
        }
        return Err(e.into());
    }
    Ok(())
}
pub fn trash(source: &Path) -> Result<PathBuf> {
    let bin = source
        .parent()
        .ok_or("Missing parent directory")?
        .join("SNote Trash");
    if !bin.try_exists()? {
        fs::create_dir(&bin)?;
    }
    if !bin.symlink_metadata()?.is_dir() {
        return Err("The trash location is not a regular folder.".into());
    }
    let dest = bin.join(source.file_name().ok_or("Missing filename")?);
    let dest = if dest.try_exists()? || companion(&dest).try_exists()? {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        bin.join(format!(
            "{}-{stamp}.{}",
            source.file_stem().unwrap_or_default().to_string_lossy(),
            source.extension().unwrap_or_default().to_string_lossy()
        ))
    } else {
        dest
    };
    relocate(source, &dest)?;
    Ok(dest)
}
pub fn validate_trash(path: &Path) -> Result<()> {
    let dir = path.parent().ok_or("Missing trash folder")?;
    if dir.file_name() != Some("SNote Trash".as_ref())
        || !dir.symlink_metadata()?.is_dir()
        || !path.symlink_metadata()?.is_file()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sdocx") || e.eq_ignore_ascii_case("pdf"))
    {
        return Err("Choose a note inside SNote Trash.".into());
    }
    Ok(())
}
pub fn purge(path: &Path) -> Result<()> {
    validate_trash(path)?;
    let layer = companion(path);
    if layer.try_exists()? {
        if !layer.symlink_metadata()?.is_file() {
            return Err("Invalid handwriting file".into());
        }
        fs::remove_file(layer)?;
    }
    fs::remove_file(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rename_delete_and_restore() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "snote-actions-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let src = dir.join("one.sdocx");
        let dst = dir.join(filename("one.sdocx", "two.sdocx")?);
        assert_eq!(filename("one.pdf", "two")?, "two.pdf");
        assert!(filename("a.pdf", "../another").is_err());
        fs::write(&src, b"original")?;
        fs::write(companion(&src), b"layer")?;
        relocate(&src, &dst)?;
        assert!(!src.exists());
        assert!(companion(&dst).exists());
        fs::write(&src, b"other")?;
        assert!(relocate(&dst, &src).is_err());
        let bin = trash(&dst)?;
        assert!(!dst.exists());
        assert_eq!(fs::read(&src)?, b"other");
        relocate(&bin, &dst)?;
        assert_eq!(fs::read(&dst)?, b"original");
        assert_eq!(fs::read(companion(&dst))?, b"layer");
        assert!(purge(&dst).is_err());
        let bin = trash(&dst)?;
        purge(&bin)?;
        assert!(!bin.exists() && !companion(&bin).exists());
        for f in [src] {
            fs::remove_file(f)?;
        }
        fs::remove_dir(dir.join("SNote Trash"))?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
