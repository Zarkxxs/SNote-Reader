//! Experimental native SDOCX writer for flat, single-layer SDK 4000 pages.
//! Preserve existing records byte-for-byte. Never reconstruct a page from its render.
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(serde::Deserialize, Clone)]
pub struct Stroke {
    pub page: usize,
    pub rgb: u32,
    pub width: f32,
    pub points: Vec<[f32; 2]>,
}
fn identity(id: &str, time: i64) -> [u8; 32] {
    Sha256::new()
        .chain_update(id.as_bytes())
        .chain_update(time.to_string())
        .finalize()
        .into()
}
fn put(b: &mut [u8], offset: usize, v: u32) {
    b[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
}
#[path = "embed.rs"]
mod embed;
pub use embed::Picture;
pub type Moves = std::collections::BTreeMap<(usize, usize), Option<[f32; 4]>>;
pub type Changes = std::collections::BTreeMap<(usize, usize), i32>;
fn base(w: u32, h: u32, time: i64, index: usize) -> Vec<u8> {
    let seed = identity(&format!("{}-{}", std::process::id(), index), time);
    let mut uid: [u8; 16] = seed[..16].try_into().unwrap();
    uid[6] = (uid[6] & 15) | 64;
    uid[8] = (uid[8] & 63) | 128;
    let hex = format!("{:032x}", u128::from_be_bytes(uid));
    let id = format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    );
    let mut b = vec![0u8; 121];
    put(&mut b, 0, 121);
    put(&mut b, 6, 105);
    b[10..18].copy_from_slice(&[2, 191, 1, 4, 0, 96, 0, 0]);
    put(&mut b, 18, 4000);
    b[22] = 36;
    b[24..60].copy_from_slice(id.as_bytes());
    b[60..68].copy_from_slice(&time.to_le_bytes());
    b[105..113].copy_from_slice(&time.to_le_bytes());
    put(&mut b, 113, w);
    put(&mut b, 117, h);
    b
}
// SDOCX stroke styles store pen size at field 3 and optional fixed width
// at field 8. Check each original float against the decoded style before
// changing it. Leave pressure, colors and all other fields byte-for-byte.
fn resize(data: &mut [u8], s: &sdocx::Stroke, factor: f32) -> Result<()> {
    let style = &s.rendering.as_ref().ok_or("Missing pen settings")?.style;
    let pos = u32::from_le_bytes(data.get(..4).ok_or("Missing base frame")?.try_into()?) as usize;
    let frame = data.get_mut(pos..).ok_or("Invalid stroke frame")?;
    if frame.len() < 14 || frame[4..6] != [1, 0] {
        return Err("Unsupported width record".into());
    }
    let mask = 11 + frame[10] as usize;
    let bits = *frame.get(mask + 1).ok_or("Missing width mask")?;
    if frame[mask] == 0 || bits & 8 == 0 {
        return Err("Missing pen size".into());
    }
    let at = u32::from_le_bytes(frame[6..10].try_into()?) as usize
        + 4 * (bits & 7).count_ones() as usize;
    let mut scale = |offset: usize, old: f32| -> Result<()> {
        let dst = frame
            .get_mut(offset..offset + 4)
            .ok_or("Incomplete pen size")?;
        let new = old * factor;
        if dst != old.to_le_bytes() || !new.is_finite() {
            return Err("Unexpected pen size field".into());
        }
        dst.copy_from_slice(&new.to_le_bytes());
        Ok(())
    };
    scale(at, style.pen_size.ok_or("Missing saved pen size")?)?;
    if let Some(old) = style.fixed_width {
        let offset = at
            + 4
            + usize::from(bits & 16 != 0)
            + style
                .legacy_partial_rectangle_data
                .as_ref()
                .map_or(0, |v| v.len() * 4)
            + 4 * usize::from(bits & 128 != 0);
        scale(offset, old)?;
    }
    Ok(())
}
fn resizable(s: &sdocx::Stroke) -> bool {
    s.rendering
        .as_ref()
        .is_some_and(|r| !r.properties.eraser && r.style.pen_size.is_some())
}

fn recolor(data: &mut [u8], rgb: i32) -> Result<()> {
    let pos = u32::from_le_bytes(data.get(..4).ok_or("Missing base frame")?.try_into()?) as usize;
    let frame = data.get_mut(pos..).ok_or("Invalid stroke frame")?;
    if frame.len() < 14 || frame[4..6] != [1, 0] || !(0..=0xffffff).contains(&rgb) {
        return Err("Invalid stroke style".into());
    }
    let mask = 11 + frame[10] as usize;
    let bits = *frame.get(mask + 1).ok_or("Missing stroke style")?;
    if frame[mask] == 0 || bits & 4 == 0 {
        return Err("This pen does not have an editable color".into());
    }
    let at = u32::from_le_bytes(frame[6..10].try_into()?) as usize
        + 4 * (bits & 3).count_ones() as usize;
    let dst = frame.get_mut(at..at + 3).ok_or("Missing color field")?;
    dst.copy_from_slice(&rgb.to_le_bytes()[..3]);
    Ok(())
}
fn encode(line: &Stroke, w: u32, h: u32, time: i64, index: usize) -> Result<Vec<u8>> {
    if line.points.is_empty()
        || line.points.len() > 65535
        || line.rgb > 0xffffff
        || !(0.1..=30.).contains(&line.width)
        || !line.points.iter().flatten().all(|v| (0.0..=1.).contains(v))
    {
        return Err("Invalid or excessively long stroke".into());
    }
    let mut b = base(w, h, time, index);
    let id = std::str::from_utf8(&b[24..60])?.to_string();
    let n = line.points.len();
    let size = 70 + 12 * n as u32;
    b.extend(size.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((size - 28).to_le_bytes());
    b.extend([2, 53, 4, 4, 142, 37, 0, 0]);
    b.extend((n as u16).to_le_bytes());
    let mut prev = [0f64; 2];
    let mut bounds = [f64::MAX, f64::MAX, 0., 0.];
    for (i, p) in line.points.iter().enumerate() {
        for a in 0..2 {
            let value = (p[a] * [w, h][a] as f32) as f64;
            bounds[a] = bounds[a].min(value);
            bounds[a + 2] = bounds[a + 2].max(value);
            if i == 0 {
                b.extend(value.to_le_bytes());
                prev[a] = value;
            } else {
                let delta = ((value - prev[a]) * 32.).round() as i32;
                if delta.unsigned_abs() > 32767 {
                    return Err("Stroke jumps too far across the page".into());
                }
                let raw = delta.unsigned_abs() as u16 | if delta < 0 { 0x8000 } else { 0 };
                b.extend(raw.to_le_bytes());
                prev[a] += delta as f64 / 32.;
            }
        }
    }
    for (i, v) in bounds.iter().enumerate() {
        b[68 + i * 8..76 + i * 8].copy_from_slice(&v.to_le_bytes());
    }
    for (first, step) in [
        (0.65f32.to_bits(), 0u16),
        (0, 8),
        (1f32.to_bits(), 0),
        (0, 0),
    ] {
        b.extend(first.to_le_bytes());
        for _ in 1..n {
            b.extend(step.to_le_bytes());
        }
    }
    b.extend(2u16.to_le_bytes());
    let width = (line.width * w as f32 / 1000.).to_bits();
    for v in [
        1,
        0xff000000 | line.rgb,
        width,
        0,
        width,
        1,
        0.33f32.to_bits(),
    ] {
        b.extend(v.to_le_bytes());
    }
    if b.len() != 121 + size as usize {
        return Err("Stroke frame size mismatch".into());
    }
    b.extend(identity(&id, time));
    let mut out = vec![1, 0, 0];
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
    Ok(out)
}
fn checked(path: &Path) -> Result<sdocx::ParsedDocument> {
    let parsed = sdocx::parse_detailed_with_options(
        path,
        &sdocx::ParseOptions {
            verify_integrity: true,
            ..Default::default()
        },
    )?;
    let r = parsed
        .integrity
        .as_ref()
        .ok_or("Missing integrity information")?;
    for c in [r.note, r.pages, r.layers, r.objects, r.manifest] {
        if c.mismatched != 0 || c.unavailable != 0 {
            return Err(format!("SDOCX integrity check failed: {c:?}").into());
        }
    }
    Ok(parsed)
}
// Samsung writes a second end tag outside the ZIP. Its timestamps may differ
// from end_tag.bin, so preserve the exact bytes after the EOCD and ZIP comment.
fn samsung_footer(source: &Path) -> Result<Vec<u8>> {
    let mut input = File::open(source)?;
    let length = input.metadata()?.len();
    let start = length.saturating_sub(131100);
    input.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    input.read_to_end(&mut tail)?;
    for (i, sig) in tail.windows(4).enumerate().rev() {
        if sig != b"PK\x05\x06" || i + 22 > tail.len() {
            continue;
        }
        let size = u32::from_le_bytes(tail[i + 12..i + 16].try_into()?) as u64;
        let offset = u32::from_le_bytes(tail[i + 16..i + 20].try_into()?) as u64;
        if size + offset != start + i as u64 {
            continue;
        }
        let end = i + 22 + u16::from_le_bytes(tail[i + 20..i + 22].try_into()?) as usize;
        let Some(footer) = tail.get(end..) else {
            continue;
        };
        if footer.is_empty() {
            return Ok(Vec::new());
        }
        if footer.ends_with(b"Document for S-Pen SDK")
            && u16::from_le_bytes(footer[..2].try_into()?) as usize + 2 == footer.len()
        {
            return Ok(footer.to_vec());
        }
    }
    Err("Unsupported Samsung archive footer".into())
}

pub fn export(source: &Path, target: &Path, lines: &[Stroke]) -> Result<()> {
    save(source, target, lines, &Changes::new(), &[])
}
pub fn save(
    source: &Path,
    target: &Path,
    lines: &[Stroke],
    changes: &Changes,
    pictures: &[Picture],
) -> Result<()> {
    save_scaled(source, target, lines, changes, pictures, 100, &Moves::new())
}
pub fn save_scaled(
    source: &Path,
    target: &Path,
    lines: &[Stroke],
    changes: &Changes,
    pictures: &[Picture],
    percent: i32,
    moves: &Moves,
) -> Result<()> {
    if moves.is_empty()
        && percent == 100
        && lines.is_empty()
        && changes.is_empty()
        && pictures.is_empty()
    {
        return Err("No strokes to save".into());
    }
    if !(50..=250).contains(&percent) {
        return Err("Unsupported ink width".into());
    }
    let factor = percent as f32 / 100.;
    let doc = checked(source)?;
    let layout = sdocx::layout_document(&doc.document);
    let mut archive = ZipArchive::new(File::open(source)?)?;
    let mut manifest = Vec::new();
    archive
        .by_name("pageIdInfo.dat")?
        .read_to_end(&mut manifest)?;
    let mut edits = HashMap::new();
    let mut moved = moves.clone();
    let mut remaining = changes.clone();
    let mut assets = Vec::new();
    let mut media = Vec::new();
    let mut next = 0;
    let mut existing = false;
    let mut discard = std::collections::HashSet::new();
    if !pictures.is_empty() || moves.values().any(Option::is_none) {
        if pictures.iter().any(|p| p.page >= layout.pages.len()) {
            return Err("Missing image page".into());
        }
        existing = archive.file_names().any(|n| n == "media/mediaInfo.dat");
        if existing {
            archive
                .by_name("media/mediaInfo.dat")?
                .read_to_end(&mut media)?;
            let m = sdocx::parse_media_manifest_bytes(&media)?;
            next = m.entries.iter().map(|e| e.bind_id).max().unwrap_or(0);
        } else {
            if archive
                .file_names()
                .any(|n| n.starts_with("media/") && !n.ends_with('/'))
            {
                return Err("Missing existing media manifest".into());
            }
            media.extend(5500u32.to_le_bytes());
            media.extend([0, 0]);
            media.extend(b"EOFX");
        }
    }
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_micros() as i64;
    if lines.iter().any(|l| l.page >= layout.pages.len()) {
        return Err("Missing page".into());
    }
    for (i, page) in layout.pages.iter().enumerate() {
        let added: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.page == i)
            .collect();
        let inserted = pictures
            .iter()
            .enumerate()
            .filter(|(_, pic)| pic.page == i)
            .collect::<Vec<_>>();
        let mut widths = HashMap::new();
        if percent != 100 {
            for o in &page.page.objects {
                if let sdocx::PageObjectContent::Stroke(stroke) = &o.content {
                    if resizable(stroke) {
                        widths.insert(o.source_offset.ok_or("Missing stroke location")?, stroke);
                    }
                }
            }
        }
        if !moves.keys().any(|k| k.0 == i)
            && widths.is_empty()
            && added.is_empty()
            && inserted.is_empty()
            && !changes.keys().any(|k| k.0 == i)
        {
            continue;
        }
        let record = &doc.stored_pages[page.source_page_index];
        let p = &record.page;
        let mut raw = Vec::new();
        archive
            .by_name(&record.archive_entry)?
            .read_to_end(&mut raw)?;
        if p.layers.layers.len() != 1
            || raw.get(120..128) != Some(&[160, 15, 0, 0, 160, 15, 0, 0])
            || p.integrity_offset + 58 != raw.len()
        {
            return Err("Only single-layer SDK 4000 pages are supported".into());
        }
        let layer = &p.layers.layers[0];
        let info = layer.metadata(&raw)?;
        if info.locked || !info.visible || layer.objects.iter().any(|o| !o.children.is_empty()) {
            return Err("Locked, hidden or grouped layer".into());
        }
        let count = layer.header_offset + layer.header_size;
        let end = p.integrity_offset - 32;
        let mut digest = Sha256::new();
        let mut kept = Vec::new();
        let mut cursor = count + 4;
        let mut removed = 0;
        for obj in &layer.objects {
            let off = obj.payload_offset;
            let stop = off + obj.declared_size as usize;
            if off != cursor + 7 || stop > end {
                return Err("Unexpected record layout".into());
            }
            let start = cursor;
            cursor = stop;
            if let Some(rect) = moved.remove(&(i, off)) {
                if raw[start] != 3 {
                    return Err("Image no longer present".into());
                }
                if let Some(rect) = rect {
                    embed::reposition(
                        &mut raw[off..stop],
                        rect,
                        page.page.width,
                        page.page.height,
                    )?;
                } else {
                    let record = &raw[off..stop];
                    if record.len() != 551 || record[252..258] != [202, 0, 0, 0, 7, 0] {
                        return Err("Unsupported image record".into());
                    }
                    let id = u32::from_le_bytes(record[393..397].try_into()?);
                    let uses=doc.document.pages.iter().flat_map(|p| &p.objects).filter(|o|matches!(&o.content,sdocx::PageObjectContent::Element(sdocx::PageElement::PlacedImage(img)) if img.media_id==Some(id))).count();
                    if uses != 1 {
                        return Err("Cannot safely delete a shared image".into());
                    }
                    discard.insert(embed::unbind(&mut media, id)?);
                    removed += 1;
                    continue;
                }
            }
            if let Some(stroke) = widths.remove(&off) {
                if changes.get(&(i, off)) != Some(&-1) {
                    if raw[start] != 1 || stop < off + 32 {
                        return Err("Invalid pen record".into());
                    }
                    resize(&mut raw[off..stop - 32], stroke, factor)?;
                }
            }
            if let Some(rgb) = remaining.remove(&(i, off)) {
                if raw[start] != 1
                    || !page.page.objects.iter().any(|o| {
                        o.source_offset == Some(off)
                            && matches!(&o.content, sdocx::PageObjectContent::Stroke(_))
                    })
                {
                    return Err("Selected stroke is no longer present".into());
                }
                if rgb == -1 {
                    removed += 1;
                    continue;
                }
                recolor(&mut raw[off..stop - 32], rgb)?;
            }
            kept.extend_from_slice(&raw[start..stop]);
            digest.update(obj.integrity_trailer);
        }
        if !widths.is_empty() {
            return Err("Missing width record".into());
        }
        if cursor != end {
            return Err("Trailing object data".into());
        }
        let mut appended = Vec::new();
        for (idx, l) in &added {
            let bytes = encode(l, page.page.width, page.page.height, time, *idx)?;
            digest.update(&bytes[bytes.len() - 32..]);
            appended.extend(bytes);
        }
        for (idx, pic) in &inserted {
            next = next.checked_add(1).ok_or("Media IDs exhausted")?;
            let name = embed::bind(&mut media, next, pic, time)?;
            let bytes = embed::frame(
                pic,
                page.page.width,
                page.page.height,
                next,
                time,
                lines.len() + idx,
            )?;
            digest.update(&bytes[bytes.len() - 32..]);
            appended.extend(bytes);
            assets.push((name, *pic));
        }
        digest.update(identity(
            &info.uuid.ok_or("Missing layer ID")?,
            info.modified_time.ok_or("Missing layer time")?,
        ));
        let layer_hash = digest.finalize();
        let page_hash = Sha256::new()
            .chain_update(layer_hash)
            .chain_update(identity(
                &p.header.uuid,
                p.header.modified_time_raw.ok_or("Missing page time")? as i64,
            ))
            .finalize();
        let old = &raw[end + 32..end + 64];
        let mut links = manifest.windows(32).enumerate().filter(|(_, v)| v == &old);
        let pos = links.next().ok_or("Missing manifest link")?.0;
        if links.next().is_some() {
            return Err("Ambiguous manifest link".into());
        }
        manifest[pos..pos + 32].copy_from_slice(&page_hash);
        put(
            &mut raw,
            count,
            (layer.objects.len() - removed + added.len() + inserted.len()).try_into()?,
        );
        raw[end..end + 32].copy_from_slice(&layer_hash);
        raw[end + 32..end + 64].copy_from_slice(&page_hash);
        kept.extend(appended);
        raw.splice(count + 4..end, kept);
        edits.insert(record.archive_entry.clone(), raw);
    }
    if !moved.is_empty() {
        return Err("Image record missing".into());
    }
    if !remaining.is_empty() {
        return Err("Stroke no longer matches the source".into());
    }
    if existing {
        edits.insert("media/mediaInfo.dat".to_owned(), std::mem::take(&mut media));
    }
    edits.insert("pageIdInfo.dat".to_string(), manifest);
    let footer = samsung_footer(source)?;
    let file = File::create_new(target)?;
    let result = (|| -> Result<()> {
        let mut writer = ZipWriter::new(file);
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            if discard.contains(entry.name()) {
                continue;
            }
            if let Some(bytes) = edits.remove(entry.name()) {
                writer.start_file(
                    entry.name(),
                    SimpleFileOptions::default().compression_method(entry.compression()),
                )?;
                writer.write_all(&bytes)?;
            } else {
                writer.raw_copy_file(entry)?;
            }
        }
        if !media.is_empty() {
            writer.start_file("media/mediaInfo.dat", SimpleFileOptions::default())?;
            writer.write_all(&media)?;
        }
        for (name, pic) in &assets {
            writer.start_file(name, SimpleFileOptions::default())?;
            writer.write_all(&pic.png)?;
        }
        let mut output = writer.finish()?;
        output.seek(SeekFrom::End(0))?;
        output.write_all(&footer)?;
        output.sync_all()?;
        drop(output);
        if samsung_footer(target)? != footer {
            return Err("Samsung footer mismatch".into());
        }
        if !edits.is_empty() {
            return Err("Missing archive entries".into());
        }
        let after = checked(target)?;
        if after.stored_pages.len() != doc.stored_pages.len() {
            return Err("Page count changed".into());
        }
        for (i, p) in layout.pages.iter().enumerate() {
            let new = &after.document.pages[p.source_page_index];
            let original = &doc.document.pages[p.source_page_index];
            let deleted = changes
                .iter()
                .filter(|((page, _), v)| *page == i && **v == -1)
                .count();
            let before = original
                .strokes()
                .into_iter()
                .count()
                .checked_sub(deleted)
                .ok_or("Invalid deleted stroke count")?;
            let images = pictures.iter().filter(|pic| pic.page == i).count();
            let resolved = |page: &sdocx::Page| {
                page.objects.iter().filter(|o|matches!(&o.content,sdocx::PageObjectContent::Element(sdocx::PageElement::PlacedImage(img)) if img.media_index.is_some())).count()
            };
            let removed_images = moves
                .iter()
                .filter(|((page, _), v)| *page == i && v.is_none())
                .count();
            if resolved(new) + removed_images != resolved(original) + images {
                return Err("Embedded image check failed".into());
            }
            let image = |o: &sdocx::PageObject| {
                matches!(
                    o.content,
                    sdocx::PageObjectContent::Element(sdocx::PageElement::PlacedImage(_))
                )
            };
            for (old, updated) in original
                .objects
                .iter()
                .filter(|o| {
                    image(o)
                        && !o
                            .source_offset
                            .is_some_and(|off| moves.get(&(i, off)) == Some(&None))
                })
                .zip(new.objects.iter().filter(|o| image(o)))
            {
                if let Some(Some(rect)) = old.source_offset.and_then(|off| moves.get(&(i, off))) {
                    let sdocx::PageObjectContent::Element(sdocx::PageElement::PlacedImage(pic)) =
                        &updated.content
                    else {
                        unreachable!()
                    };
                    let b = &pic.bbox;
                    let w = new.width as f32;
                    let h = new.height as f32;
                    let actual = [
                        b.x_min as f32 / w,
                        b.y_min as f32 / h,
                        b.x_max as f32 / w,
                        b.y_max as f32 / h,
                    ];
                    if actual.iter().zip(rect).any(|(a, b)| (a - b).abs() > 0.0001) {
                        return Err("Image position did not save".into());
                    }
                }
            }
            let mut iter = new.objects.iter().filter_map(|o| {
                if let sdocx::PageObjectContent::Stroke(s) = &o.content {
                    Some(s)
                } else {
                    None
                }
            });
            for obj in &original.objects {
                if !matches!(obj.content, sdocx::PageObjectContent::Stroke(_)) {
                    continue;
                }
                let change = obj
                    .source_offset
                    .and_then(|off| changes.get(&(i, off)))
                    .copied();
                if change == Some(-1) {
                    continue;
                }
                let stroke = iter.next().ok_or("Missing original stroke")?;
                if let sdocx::PageObjectContent::Stroke(old) = &obj.content {
                    if percent != 100 && resizable(old) {
                        let saved = stroke.rendering.as_ref().ok_or("Missing saved width")?;
                        let original = &old.rendering.as_ref().unwrap().style;
                        if saved.style.pen_size != original.pen_size.map(|v| v * factor)
                            || saved.style.fixed_width != original.fixed_width.map(|v| v * factor)
                        {
                            return Err("Saved width mismatch".into());
                        }
                    }
                }
                if let Some(rgb) = change {
                    if stroke
                        .color
                        .as_ref()
                        .map(|c| i32::from_be_bytes([0, c.r, c.g, c.b]))
                        != Some(rgb)
                    {
                        return Err("Saved color mismatch".into());
                    }
                }
            }
            let strokes = new.strokes().into_iter().collect::<Vec<_>>();
            let added = lines.iter().filter(|l| l.page == i).collect::<Vec<_>>();
            if strokes.len() != before + added.len() {
                return Err("Stroke count mismatch".into());
            }
            for (s, l) in strokes[before..].iter().zip(added) {
                if s.points.len() != l.points.len()
                    || s.color
                        .as_ref()
                        .map(|c| u32::from_be_bytes([0, c.r, c.g, c.b]))
                        != Some(l.rgb)
                    || s.points.iter().zip(&l.points).any(|(a, b)| {
                        (a.x - b[0] as f64 * new.width as f64).abs() > 0.05
                            || (a.y - b[1] as f64 * new.height as f64).abs() > 0.05
                    })
                {
                    return Err("Stroke verification failed".into());
                }
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(target);
    }
    result
}

// Build, reparse and verify first. Keep an independent backup before replacing a local note.
pub fn update(source: &Path, lines: &[Stroke]) -> Result<std::path::PathBuf> {
    replace(source, lines, &Changes::new(), &[])
}
pub fn replace(
    source: &Path,
    lines: &[Stroke],
    changes: &Changes,
    pictures: &[Picture],
) -> Result<std::path::PathBuf> {
    if source.symlink_metadata()?.file_type().is_symlink() {
        return Err("Save a copy instead of replacing a link".into());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let tmp = source.with_file_name(format!(".handwriting-{stamp}.tmp"));
    let backup = source.with_extension(format!("sdocx.{stamp}.bak"));
    let metadata = source.metadata()?;
    save(source, &tmp, lines, changes, pictures)?;
    let result = (|| -> Result<()> {
        let mut original = File::open(source)?;
        let mut out = File::create_new(&backup)?;
        std::io::copy(&mut original, &mut out)?;
        out.sync_all()?;
        if source.metadata()?.modified()? != metadata.modified()?
            || source.metadata()?.len() != metadata.len()
        {
            return Err("Note changed while saving".into());
        }
        std::fs::set_permissions(&tmp, metadata.permissions())?;
        std::fs::rename(&tmp, source)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result?;
    Ok(backup)
}

// Save every revision from the same immutable baseline. Native offsets never
// refer to a previous iteration of the edited file.
pub fn commit(
    base: &Path,
    dest: &Path,
    lines: &[Stroke],
    changes: &Changes,
    pictures: &[Picture],
) -> Result<()> {
    commit_scaled(base, dest, lines, changes, pictures, 100, &Moves::new())
}
pub fn commit_scaled(
    base: &Path,
    dest: &Path,
    lines: &[Stroke],
    changes: &Changes,
    pictures: &[Picture],
    percent: i32,
    moves: &Moves,
) -> Result<()> {
    if base == dest || dest.symlink_metadata()?.file_type().is_symlink() {
        return Err("Unsafe edit destination".into());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let tmp = dest.with_file_name(format!(".snote-save-{stamp}.tmp"));
    let metadata = dest.metadata()?;
    if moves.is_empty()
        && percent == 100
        && lines.is_empty()
        && changes.is_empty()
        && pictures.is_empty()
    {
        let mut f = File::create_new(&tmp)?;
        std::io::copy(&mut File::open(base)?, &mut f)?;
        f.sync_all()?;
    } else {
        save_scaled(base, &tmp, lines, changes, pictures, percent, moves)?;
    }
    let result = (|| -> Result<()> {
        if dest.metadata()?.modified()? != metadata.modified()? {
            return Err("Note changed while saving".into());
        }
        std::fs::set_permissions(&tmp, metadata.permissions())?;
        std::fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
