use super::{Bitmap, Result, decode_pdf, dimensions};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub struct PdfDocument {
    path: PathBuf,
    pub ratios: Vec<f32>,
}
fn info(path: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("pdfinfo")
        .env("LC_ALL", "C")
        .args(args)
        .arg(path)
        .output()
        .map_err(|_| "Install poppler-utils to open PDFs.")?;
    if !out.status.success() {
        return Err("Cannot read PDF. Check the file and remove password protection.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
impl PdfDocument {
    pub fn open(path: &Path) -> Result<Self> {
        let path = std::fs::canonicalize(path)?;
        let count = info(&path, &[])?
            .lines()
            .rev()
            .find_map(|s| s.strip_prefix("Pages:")?.trim().parse::<usize>().ok())
            .filter(|n| (1..=100000).contains(n))
            .ok_or("Invalid PDF page count")?;
        let detail = info(&path, &["-f", "1", "-l", &count.to_string(), "-box"])?;
        let ratios = parse_sizes(&detail, count)?;
        Ok(Self { path, ratios })
    }
    pub fn render(&self, index: usize, width: u32) -> Result<Bitmap> {
        let ratio = *self.ratios.get(index).ok_or("Page not found")?;
        let (w, h) = dimensions(width, ratio)?;
        let page = (index + 1).to_string();
        let out = Command::new("pdftoppm")
            .args([
                "-f",
                &page,
                "-l",
                &page,
                "-singlefile",
                "-cropbox",
                "-scale-to",
                &w.max(h).to_string(),
                "-png",
            ])
            .arg(&self.path)
            .output()
            .map_err(|_| "Install poppler-utils to render PDFs.")?;
        if !out.status.success() {
            return Err("Could not render PDF page.".into());
        }
        decode_pdf(out.stdout)
    }
}
fn parse_sizes(detail: &str, count: usize) -> Result<Vec<f32>> {
    let mut sizes = vec![0f32; count];
    let mut rotated = vec![false; count];
    for line in detail.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some("Page") {
            continue;
        }
        let token = fields.next();
        let (idx, kind) = match token.and_then(|v| v.parse::<usize>().ok()) {
            Some(n) if n > 0 && n <= count => (n - 1, fields.next()),
            None if count == 1 => (0, token),
            _ => continue,
        };
        match kind {
            Some("size:") => {
                let w: f32 = fields.next().ok_or("Missing width")?.parse()?;
                let h: f32 = fields.nth(1).ok_or("Missing height")?.parse()?;
                sizes[idx] = h / w;
            }
            Some("rot:") => {
                rotated[idx] = matches!(fields.next(), Some("90" | "270" | "-90" | "-270"))
            }
            _ => {}
        }
    }
    for (ratio, rotate) in sizes.iter_mut().zip(rotated) {
        if rotate {
            *ratio = ratio.recip();
        }
        if !ratio.is_finite() || *ratio <= 0. {
            return Err("Invalid PDF page size".into());
        }
    }
    Ok(sizes)
}
#[test]
fn mixed_sizes() {
    assert_eq!(
        parse_sizes(
            "Page    1 size: 100 x 200 pts\nPage 1 rot: 90\nPage 2 size: 300 x 600 pts",
            2
        )
        .unwrap(),
        [0.5, 2.]
    );
    assert_eq!(
        parse_sizes("Page size: 612 x 792 pts (letter)\nPage rot: 0", 1).unwrap(),
        [792. / 612.]
    );
    assert!(parse_sizes("Page 1 size: 0 x 1 pts", 1).is_err());
}
