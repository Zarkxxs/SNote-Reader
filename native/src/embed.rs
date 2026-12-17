//! SDK 4000 rectangular picture object and media binding.
use super::*;
#[derive(Clone)]
pub struct Picture {
    pub page: usize,
    pub rect: [f32; 4],
    pub png: Vec<u8>,
}
fn doubles(b: &mut [u8], at: usize, values: &[f64]) {
    for (i, x) in values.iter().enumerate() {
        b[at + i * 8..at + i * 8 + 8].copy_from_slice(&x.to_le_bytes());
    }
}
pub(super) fn frame(
    pic: &Picture,
    w: u32,
    h: u32,
    id: u32,
    time: i64,
    index: usize,
) -> Result<Vec<u8>> {
    let [l, t, r, b] = pic.rect;
    if !pic.rect.iter().all(|n| (0.0..=1.).contains(n))
        || l >= r
        || t >= b
        || !pic.png.starts_with(b"\x89PNG\r\n\x1a\n")
        || pic.png.len() < 24
    {
        return Err("Invalid image placement".into());
    }
    let pw = u32::from_be_bytes(pic.png[16..20].try_into()?);
    let ph = u32::from_be_bytes(pic.png[20..24].try_into()?);
    let [l, t, r, b] = [l * w as f32, t * h as f32, r * w as f32, b * h as f32].map(f64::from);
    let mut data = base(w, h, time, index);
    let uuid = std::str::from_utf8(&data[24..60])?.to_owned();
    data.resize(519, 0);
    put(&mut data, 0, 122);
    data[15] = 224;
    data[121] = 2;
    doubles(&mut data, 68, &[l, t, r, b]);
    // Shape handles and border.
    data[122..140].copy_from_slice(&[130, 0, 0, 0, 6, 0, 91, 0, 0, 0, 1, 0, 1, 12, 4, 0, 0, 0]);
    doubles(
        &mut data,
        140,
        &[
            (l + r) / 2.,
            t,
            r,
            (t + b) / 2.,
            (l + r) / 2.,
            b,
            l,
            (t + b) / 2.,
        ],
    );
    data[204] = 4;
    data[213] = 19;
    data[217] = 1;
    data[219] = 2;
    data[223] = 255;
    data[236] = 12;
    // Closed rectangular path with a full-scale bitmap fill.
    data[252..273].copy_from_slice(&[
        202, 0, 0, 0, 7, 0, 135, 0, 0, 0, 1, 0, 4, 32, 0, 0, 0, 4, 0, 0, 0,
    ]);
    doubles(&mut data, 273, &[l, t, r, b]);
    data[309] = 73;
    data[313] = 5;
    for (i, xy) in [[l, t], [r, t], [r, b], [l, b]].iter().enumerate() {
        data[317 + 17 * i] = if i == 0 { 1 } else { 2 };
        doubles(&mut data, 318 + 17 * i, xy);
    }
    data[385] = 6;
    data[387] = 62;
    data[391] = 2;
    put(&mut data, 393, id);
    put(&mut data, 421, 100f32.to_bits());
    put(&mut data, 425, 100f32.to_bits());
    put(&mut data, 450, w);
    data[454..471].copy_from_slice(&[65, 0, 0, 0, 3, 0, 17, 0, 0, 0, 1, 0, 4, 2, 0, 2, 0]);
    put(&mut data, 479, pw);
    put(&mut data, 483, ph);
    doubles(&mut data, 487, &[l, t, r, b]);
    data.extend(identity(&uuid, time));
    let mut record = vec![3, 0, 0];
    record.extend((data.len() as u32).to_le_bytes());
    record.extend(data);
    Ok(record)
}
pub(super) fn bind(manifest: &mut Vec<u8>, id: u32, pic: &Picture, time: i64) -> Result<String> {
    let parsed = sdocx::parse_media_manifest_bytes(manifest)?;
    let end = manifest.len() - parsed.trailing_data.len() - 4;
    let name = format!("{id}@ink_{time}.png");
    let mut entry = id.to_le_bytes().to_vec();
    entry.extend((name.len() as u16).to_le_bytes());
    for c in name.encode_utf16() {
        entry.extend(c.to_le_bytes());
    }
    entry.extend(format!("{:x}", Sha256::digest(&pic.png)).bytes());
    entry.extend(1u16.to_le_bytes());
    entry.extend(time.to_le_bytes());
    entry.push(1);
    let n = u16::try_from(parsed.entries.len() + 1)?;
    manifest[4..6].copy_from_slice(&n.to_le_bytes());
    manifest.splice(
        end..end,
        (entry.len() as u32).to_le_bytes().into_iter().chain(entry),
    );
    Ok(format!("media/{name}"))
}

// Update only the bounds, handles and rectangle path in a record emitted by frame().
pub(super) fn reposition(data: &mut [u8], rect: [f32; 4], w: u32, h: u32) -> Result<()> {
    let [l, t, r, b] = rect;
    if data.len() != 551
        || data[122..132] != [130, 0, 0, 0, 6, 0, 91, 0, 0, 0]
        || data[252..262] != [202, 0, 0, 0, 7, 0, 135, 0, 0, 0]
        || data[454..460] != [65, 0, 0, 0, 3, 0]
        || !rect.iter().all(|v| (0.0..=1.).contains(v))
        || l >= r
        || t >= b
    {
        return Err("Unsupported image placement".into());
    }
    let [l, t, r, b] = [l * w as f32, t * h as f32, r * w as f32, b * h as f32].map(f64::from);
    for at in [68, 273, 487] {
        doubles(data, at, &[l, t, r, b]);
    }
    doubles(
        data,
        140,
        &[
            (l + r) / 2.,
            t,
            r,
            (t + b) / 2.,
            (l + r) / 2.,
            b,
            l,
            (t + b) / 2.,
        ],
    );
    for (i, xy) in [[l, t], [r, t], [r, b], [l, b]].iter().enumerate() {
        doubles(data, 318 + 17 * i, xy);
    }
    Ok(())
}

// Retain unrelated manifest entries verbatim. Only remove single-use PNGs
// created by this editor, never Samsung-owned or shared resources.
pub(super) fn unbind(media: &mut Vec<u8>, id: u32) -> Result<String> {
    let info = sdocx::parse_media_manifest_bytes(media)?;
    let mut start = 6;
    let count = info.entries.len();
    for entry in info.entries {
        let n = u32::from_le_bytes(media[start..start + 4].try_into()?) as usize;
        let end = start + 4 + n;
        if entry.bind_id == id {
            let prefix = format!("{id}@ink_");
            if entry.reference_count != 1
                || entry
                    .file_name
                    .strip_prefix(&prefix)
                    .and_then(|x| x.strip_suffix(".png"))
                    .and_then(|x| x.parse::<u64>().ok())
                    .is_none()
            {
                return Err("Cannot delete this image safely".into());
            }
            media.drain(start..end);
            media[4..6].copy_from_slice(&((count - 1) as u16).to_le_bytes());
            return Ok(format!("media/{}", entry.file_name));
        }
        start = end;
    }
    Err("Missing image binding".into())
}
