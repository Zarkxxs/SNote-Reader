use resvg::tiny_skia::{Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};
use serde::{Deserialize, Serialize};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Line {
    pub page: usize,
    pub rgb: u32,
    pub width: f32,
    pub points: Vec<[f32; 2]>,
}

impl Line {
    pub fn valid(&self, pages: usize) -> bool {
        self.page < pages
            && self.rgb <= 0xffffff
            && (0.1..=30.).contains(&self.width)
            && !self.points.is_empty()
            && self.points.iter().flatten().all(|p| (0.0..=1.).contains(p))
    }
    fn paint(&self, map: &mut Pixmap, weight: i32) {
        Self::paint_path(
            map,
            &self.points,
            self.rgb,
            self.width * weight as f32 / 100.,
            255,
        );
    }
    fn paint_path(map: &mut Pixmap, points: &[Point], rgb: u32, width: f32, alpha: u8) {
        let w = map.width() as f32;
        let h = map.height() as f32;
        let mut pen = Paint::default();
        pen.set_color(Color::from_rgba8(
            (rgb >> 16) as u8,
            (rgb >> 8) as u8,
            rgb as u8,
            alpha,
        ));
        let size = (width * w / 1000.).max(0.8);
        let [x, y] = points[0];
        if points.len() == 1 {
            if let Some(dot) = PathBuilder::from_circle(x * w, y * h, size / 2.) {
                map.fill_path(&dot, &pen, Default::default(), Transform::identity(), None);
            }
            return;
        }
        let mut path = PathBuilder::new();
        path.move_to(x * w, y * h);
        for &[a, b] in &points[1..] {
            path.line_to(a * w, b * h);
        }
        if let Some(path) = path.finish() {
            map.stroke_path(
                &path,
                &pen,
                &Stroke {
                    width: size,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    }
}

// Stroke the expanded contour so selection never replaces the handwriting.
fn selection_border(map: &mut Pixmap, points: &[Point], thickness: Option<f32>, unit: f32) {
    use resvg::tiny_skia::StrokeDash;
    let Some(&[x, y]) = points.first() else {
        return;
    };
    let (w, h) = (map.width() as f32, map.height() as f32);
    let path = if points.iter().all(|p| *p == [x, y]) {
        PathBuilder::from_circle(x * w, y * h, thickness.unwrap_or(0.) / 2. + 2.5 * unit)
    } else {
        let mut builder = PathBuilder::new();
        builder.move_to(x * w, y * h);
        for &[a, b] in &points[1..] {
            builder.line_to(a * w, b * h);
        }
        let Some(center) = builder.finish() else {
            return;
        };
        if let Some(size) = thickness {
            center.stroke(
                &Stroke {
                    width: size + 5. * unit,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                1.,
            )
        } else {
            Some(center)
        }
    };
    let Some(path) = path else { return };
    let mut paint = Paint::default();
    for (size, color) in [
        (2.6, Color::from_rgba8(255, 255, 255, 235)),
        (1.4, Color::from_rgba8(32, 103, 230, 255)),
    ] {
        paint.set_color(color);
        let style = Stroke {
            width: size * unit,
            line_join: LineJoin::Round,
            dash: StrokeDash::new(vec![5. * unit, 3.5 * unit], 0.),
            ..Default::default()
        };
        map.stroke_path(&path, &paint, &style, Transform::identity(), None);
    }
}

impl Layer {
    pub fn dirty(&self) -> bool {
        self.working.len() > self.saved.len()
            || !self.changes.is_empty()
            || !self.deleted_photos.is_empty()
            || self.images.len() != self.saved_images.len()
            || self
                .images
                .iter()
                .zip(&self.saved_images)
                .any(|((p, _), (_, rect))| p.rect != *rect)
    }
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.outline = None;
        self.anchor = None;
    }
    pub fn count(&self) -> usize {
        self.selected.len()
    }
    pub fn lasso(&mut self, page: usize, p: Point, event: i32) {
        if event == 0 {
            self.clear_selection();
            self.outline = Some(Line {
                page,
                rgb: 0x358aff,
                width: 2.,
                points: vec![p],
            });
            return;
        }
        let Some(path) = &mut self.outline else {
            return;
        };
        if page != path.page {
            return;
        }
        path.points.push(p);
        if event != 2 {
            return;
        }
        if path.points.len() < 3 {
            self.clear_selection();
            return;
        }
        path.points.push(path.points[0]);
        let inside = |point: &Point| {
            let [x, y] = *point;
            let mut yes = false;
            for pair in path.points.windows(2) {
                let [a, b] = pair[0];
                let [c, d] = pair[1];
                if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
                    yes = !yes;
                }
            }
            yes
        };
        for (i, l) in self.working.iter().enumerate().skip(self.saved.len()) {
            if l.page == page && l.points.iter().all(&inside) {
                self.selected.push((false, i));
            }
        }
        for (i, l) in self.originals[page].iter().enumerate() {
            if self.changes.get(&(page, l.offset)) != Some(&-1) && l.points.iter().all(&inside) {
                self.selected.push((true, i));
            }
        }
    }
    pub fn apply_selection(&mut self, color: Option<u32>) {
        let Some(path) = &self.outline else {
            return;
        };
        if self.selected.is_empty() {
            return;
        }
        let page = path.page;
        let mut colors = vec![];
        for &(native, i) in self.selected.iter().rev() {
            if native {
                let key = (page, self.originals[page][i].offset);
                self.prior.push((
                    key,
                    self.changes.insert(key, color.map_or(-1, |v| v as i32)),
                ));
            } else if let Some(rgb) = color {
                colors.push((i, self.working[i].rgb));
                self.working[i].rgb = rgb;
            } else {
                self.removed.push((i, self.working.remove(i)));
            }
        }
        self.undo.push(Undo::Modify(
            std::mem::take(&mut self.removed),
            std::mem::take(&mut self.prior),
            colors,
        ));
        self.clear_selection();
    }
    pub fn image(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
        if !matches!(
            reader.format(),
            Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
        ) {
            return Err("Choose a PNG or JPEG image".into());
        }
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(192 << 20);
        reader.limits(limits);
        let decoded = reader.decode()?;
        let small = if decoded.width().max(decoded.height()) > 2048 {
            decoded.thumbnail(2048, 2048)
        } else {
            decoded
        };
        let mut png = std::io::Cursor::new(Vec::new());
        small.write_to(&mut png, image::ImageFormat::Png)?;
        self.pending = Some(Pixmap::decode_png(png.get_ref())?);
        Ok(())
    }
    pub fn load_photos(&mut self, photos: Vec<crate::worker::Photo>) {
        for (page, off, rect, img) in photos {
            self.saved_images.push((off, rect));
            self.images.push((
                writer::Picture {
                    page,
                    rect,
                    png: Vec::new(),
                },
                img,
            ));
        }
    }
    pub fn end_drag(&mut self) {
        if let Some((i, _, rect)) = self.drag.take()
            && self.images[i].0.rect != rect
        {
            self.undo.push(Undo::Move(i, rect));
            self.schedule();
        }
    }
    pub fn delete_photo(&mut self) {
        self.end_drag();
        if let Some(i) = self.selected_photo.take()
            && self.deleted_photos.insert(i)
        {
            self.undo.push(Undo::DeletePhoto(i));
            self.schedule();
        }
    }
    pub fn move_photo(&mut self, page: usize, pt: Point, event: i32, w: f32, h: f32) {
        if event == 0 {
            self.end_drag();
            self.corner = None;
            if let Some(i) = self.selected_photo {
                let pic = &self.images[i].0;
                if pic.page == page {
                    let rect = pic.rect;
                    let mut nearest = 12. * 12.;
                    for (x, y) in [(0, 1), (2, 1), (2, 3), (0, 3)] {
                        let dist =
                            ((pt[0] - rect[x]) * w).powi(2) + ((pt[1] - rect[y]) * h).powi(2);
                        if dist <= nearest {
                            nearest = dist;
                            self.corner = Some((x, y));
                        }
                    }
                    if self.corner.is_some() {
                        self.drag = Some((i, pt, rect));
                        return;
                    }
                }
            }
            self.drag = self
                .images
                .iter()
                .enumerate()
                .rev()
                .find_map(|(i, (pic, _))| {
                    let [l, t, r, b] = pic.rect;
                    (pic.page == page
                        && !self.deleted_photos.contains(&i)
                        && (l..=r).contains(&pt[0])
                        && (t..=b).contains(&pt[1]))
                    .then_some((i, pt, pic.rect))
                });
            self.selected_photo = self.drag.map(|(i, _, _)| i);
            return;
        }
        let Some((i, start, rect)) = self.drag else {
            return;
        };
        if self.images[i].0.page == page {
            let [l, t, r, b] = rect;
            if let Some((x, y)) = self.corner {
                let ax = rect[2 - x];
                let ay = rect[4 - y];
                let vx = rect[x] - ax;
                let vy = rect[y] - ay;
                let max = ((if vx > 0. { 1. - ax } else { ax }) / vx.abs())
                    .min((if vy > 0. { 1. - ay } else { ay }) / vy.abs());
                let len2 = (w * vx).powi(2) + (h * vy).powi(2);
                let scale = 1.
                    + ((pt[0] - start[0]) * vx * w * w + (pt[1] - start[1]) * vy * h * h)
                        / len2.max(0.000001);
                let min = (32. / len2.sqrt()).min(1.).min(max);
                let scale = scale.clamp(min, max);
                let mut out = rect;
                out[x] = (ax + vx * scale).clamp(0., 1.);
                out[y] = (ay + vy * scale).clamp(0., 1.);
                self.images[i].0.rect = out;
            } else {
                let dx = (pt[0] - start[0]).clamp(-l, 1. - r);
                let dy = (pt[1] - start[1]).clamp(-t, 1. - b);
                self.images[i].0.rect = [l + dx, t + dy, (r + dx).min(1.), (b + dy).min(1.)];
            }
        }
        if event == 2 {
            self.end_drag();
        }
    }
    pub fn place(&mut self, page: usize, p: Point, event: i32, ratio: f32) {
        if event == 0 {
            self.anchor = Some(p);
            return;
        }
        let Some(anchor) = self.anchor else {
            return;
        };
        let mid = [(anchor[0] + p[0]) / 2., (anchor[1] + p[1]) / 2.];
        let Some(image) = &self.pending else {
            return;
        };
        let aspect = image.height() as f32 / image.width() as f32 / ratio;
        let dx = (p[0] - anchor[0]).abs();
        let w = (if dx < 0.025 { 0.4 } else { dx }).min(1. / aspect);
        let h = w * aspect;
        let x = (mid[0] - w / 2.).clamp(0., 1. - w);
        let y = (mid[1] - h / 2.).clamp(0., (1. - h).max(0.));
        let rect = [x, y, (x + w).min(1.), (y + h).min(1.)];
        self.outline = Some(Line {
            page,
            rgb: 0x358aff,
            width: 2.,
            points: vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]],
        });
        if event == 2 {
            if let Ok(png) = image.encode_png() {
                self.images.push((
                    writer::Picture { page, rect, png },
                    self.pending.take().unwrap(),
                ));
                self.undo.push(Undo::Image);
                self.selected_photo = Some(self.images.len() - 1);
            }
            self.clear_selection();
        }
    }
    pub fn original_ink(
        &self,
        page: usize,
        width: f32,
        ratio: f32,
        ink: &crate::engine::Ink,
        mode: u8,
    ) -> Image {
        let Some(lines) = self
            .originals
            .get(page)
            .filter(|v| ink.editing && !v.is_empty())
        else {
            return Image::default();
        };
        let w = (width * 1.25).min(2000.).min(4096. / ratio).max(1.);
        let Some(mut map) = Pixmap::new(w as u32, (w * ratio).clamp(1., 4096.) as u32) else {
            return Image::default();
        };
        for l in lines {
            let v = self
                .changes
                .get(&(page, l.offset))
                .copied()
                .unwrap_or(l.rgb);
            if v < 0 {
                continue;
            }
            let rgb = ink.replacements.get(&v).copied().unwrap_or(v);
            let rgb = match (mode, rgb) {
                (1, 0xffffff) => 0,
                (2, 0) => 0xffffff,
                _ => rgb,
            };
            Line::paint_path(
                &mut map,
                &l.points,
                rgb as u32,
                l.width * 10. * ink.width as f32,
                l.alpha,
            );
        }
        Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            map.data(),
            map.width(),
            map.height(),
        ))
    }
    pub fn overlay(&self, page: usize, width: f32, ratio: f32, weight: i32) -> Image {
        let mut matching = self.working.iter().filter(|l| l.page == page).peekable();
        let outline = self.outline.as_ref().filter(|l| l.page == page);
        if matching.peek().is_none()
            && outline.is_none()
            && (self.target.is_none() || !self.images.iter().any(|(p, _)| p.page == page))
        {
            return Image::default();
        }
        let w = (width * 1.5).min(2400.).min(4096. / ratio).max(1.);
        let Some(mut map) = Pixmap::new(w as u32, (w * ratio).clamp(1., 4096.) as u32) else {
            return Image::default();
        };
        for (i, (p, img)) in self.images.iter().enumerate() {
            if self.deleted_photos.contains(&i) {
                continue;
            }
            if self.target.is_none() || p.page != page {
                continue;
            }
            let [x, y, r, b] = p.rect;
            let transform = Transform::from_scale(
                (r - x) * w / img.width() as f32,
                (b - y) * w * ratio / img.height() as f32,
            )
            .post_translate(x * w, y * w * ratio);
            map.draw_pixmap(0, 0, img.as_ref(), &Default::default(), transform, None);
        }
        for line in matching {
            line.paint(&mut map, weight);
        }
        if self.moving {
            let unit = (map.width() as f32 / width.max(1.)).max(0.65);
            for (i, (pic, _)) in self.images.iter().enumerate() {
                if self.deleted_photos.contains(&i) {
                    continue;
                }
                if pic.page != page {
                    continue;
                }
                let [l, t, r, b] = pic.rect;
                selection_border(
                    &mut map,
                    &[[l, t], [r, t], [r, b], [l, b], [l, t]],
                    None,
                    unit,
                );
                if self.selected_photo == Some(i) {
                    let mut paint = Paint::default();
                    for (x, y) in [(l, t), (r, t), (r, b), (l, b)] {
                        for (radius, color) in [
                            (6., Color::WHITE),
                            (4.3, Color::from_rgba8(32, 103, 230, 255)),
                        ] {
                            paint.set_color(color);
                            if let Some(dot) = PathBuilder::from_circle(
                                x * map.width() as f32,
                                y * map.height() as f32,
                                radius * unit,
                            ) {
                                map.fill_path(
                                    &dot,
                                    &paint,
                                    Default::default(),
                                    Transform::identity(),
                                    None,
                                );
                            }
                        }
                    }
                }
            }
        }
        if let Some(path) = outline {
            let unit = (map.width() as f32 / width.max(1.)).max(0.65);
            selection_border(&mut map, &path.points, None, unit);
            for &(native, index) in &self.selected {
                let (points, size) = if native {
                    let l = &self.originals[page][index];
                    (&l.points, l.width * weight as f32 / 100.)
                } else {
                    let l = &self.working[index];
                    (&l.points, l.width * weight as f32 / 100000.)
                };
                let thickness = map.width() as f32 * size;
                selection_border(&mut map, points, Some(thickness), unit);
            }
        }
        Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            map.data(),
            map.width(),
            map.height(),
        ))
    }
}
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[derive(Default)]
pub struct Layer {
    pub source: PathBuf,
    stamp: Option<std::time::SystemTime>,
    pub saved: Vec<Line>,
    pub working: Vec<Line>,
    pub page_count: usize,
    pub active: bool,
    pub target: Option<PathBuf>,
    destination_stamp: Option<std::time::SystemTime>,
    due: Option<std::time::Instant>,
    task: Option<std::thread::JoinHandle<Result<std::time::SystemTime, String>>>,
    error: Option<String>,
    pub originals: Vec<Vec<crate::worker::Original>>,
    pub changes: writer::Changes,
    prior: Vec<((usize, usize), Option<i32>)>,
    pub outline: Option<Line>,
    selected: Vec<(bool, usize)>,
    images: Vec<(writer::Picture, Pixmap)>,
    saved_images: Vec<(usize, [f32; 4])>,
    pub moving: bool,
    pub selected_photo: Option<usize>,
    deleted_photos: std::collections::BTreeSet<usize>,
    corner: Option<(usize, usize)>,
    drag: Option<(usize, Point, [f32; 4])>,
    pub pending: Option<Pixmap>,
    anchor: Option<Point>,
    undo: Vec<Undo>,
    sweep: Option<(usize, [f32; 2])>,
    removed: Vec<(usize, Line)>,
}
fn sidecar(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".ink.json");
    name.into()
}
fn read(path: &Path, pages: usize) -> io::Result<Vec<Line>> {
    let file = match fs::File::open(sidecar(path)) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let lines: Vec<Line> = serde_json::from_reader(io::BufReader::new(file))?;
    if lines.iter().any(|l| !l.valid(pages)) {
        return Err(io::Error::other("Invalid handwriting layer"));
    }
    Ok(lines)
}
enum Undo {
    Draw,
    Modify(
        Vec<(usize, Line)>,
        Vec<((usize, usize), Option<i32>)>,
        Vec<(usize, u32)>,
    ),
    Image,
    Move(usize, [f32; 4]),
    DeletePhoto(usize),
}

type Point = [f32; 2];
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn distance2(p: Point, a: Point, b: Point) -> f32 {
    let ab = sub(b, a);
    let ap = sub(p, a);
    let t = (dot(ap, ab) / dot(ab, ab).max(f32::EPSILON)).clamp(0., 1.);
    let delta = sub(ap, [t * ab[0], t * ab[1]]);
    dot(delta, delta)
}
fn side(p: Point, a: Point, b: Point) -> f32 {
    let v = sub(b, a);
    let u = sub(p, a);
    v[0] * u[1] - v[1] * u[0]
}
fn hit(a: Point, b: Point, c: Point, d: Point, r: f32) -> bool {
    (side(c, a, b) * side(d, a, b) < 0. && side(a, c, d) * side(b, c, d) < 0.)
        || distance2(a, c, d)
            .min(distance2(b, c, d))
            .min(distance2(c, a, b))
            .min(distance2(d, a, b))
            <= r * r
}
impl Layer {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || !self.removed.is_empty() || !self.prior.is_empty()
    }
    pub fn finish(&mut self) {
        self.active = false;
        self.sweep = None;
        if !self.removed.is_empty() || !self.prior.is_empty() {
            self.undo.push(Undo::Modify(
                std::mem::take(&mut self.removed),
                std::mem::take(&mut self.prior),
                vec![],
            ));
        }
    }
    pub fn reset(&mut self) {
        self.finish();
        self.clear_selection();
        self.pending = None;
        self.drag = None;
        self.deleted_photos.clear();
        self.selected_photo = None;
        self.images.truncate(self.saved_images.len());
        for ((pic, _), (_, rect)) in self.images.iter_mut().zip(&self.saved_images) {
            pic.rect = *rect;
        }
        self.changes.clear();
        self.undo.clear();
        self.working = self.saved.clone();
    }
    pub fn draw(&mut self, line: Line) {
        self.finish();
        self.active = true;
        self.working.push(line);
        self.undo.push(Undo::Draw);
    }
    pub fn undo(&mut self) {
        self.finish();
        match self.undo.pop() {
            Some(Undo::Draw) => {
                self.working.pop();
            }
            Some(Undo::DeletePhoto(i)) => {
                self.deleted_photos.remove(&i);
            }
            Some(Undo::Move(i, rect)) => self.images[i].0.rect = rect,
            Some(Undo::Image) => {
                self.images.pop();
            }
            Some(Undo::Modify(lines, old, colors)) => {
                for (i, rgb) in colors {
                    self.working[i].rgb = rgb;
                }
                for (key, value) in old.into_iter().rev() {
                    if let Some(v) = value {
                        self.changes.insert(key, v);
                    } else {
                        self.changes.remove(&key);
                    }
                }
                for (i, l) in lines.into_iter().rev() {
                    self.working.insert(i, l);
                }
            }
            None => {}
        }
    }
    pub fn erase(
        &mut self,
        page: usize,
        p: Point,
        event: i32,
        width: f32,
        height: f32,
        weight: i32,
    ) -> bool {
        if event == 0 {
            self.finish();
            self.sweep = Some((page, p));
        }
        let Some((old, prev)) = self.sweep else {
            return false;
        };
        if old != page {
            self.finish();
            return false;
        }
        let scale = |[x, y]: Point| [x * width, y * height];
        let a = scale(prev);
        let b = scale(p);
        let mut changed = false;
        for i in (self.saved.len()..self.working.len()).rev() {
            let l = &self.working[i];
            if l.page != page {
                continue;
            }
            let r = 9. + l.width * width * weight as f32 / 200000.;
            let mut last = scale(l.points[0]);
            if l.points.iter().any(|&pt| {
                let next = scale(pt);
                let h = hit(a, b, last, next, r);
                last = next;
                h
            }) {
                self.removed.push((i, self.working.remove(i)));
                changed = true;
            }
        }
        if let Some(lines) = self.originals.get(page) {
            for l in lines {
                let radius = 9. + l.width * width * weight as f32 / 200.;
                let [x, y, r, d] = l.bounds;
                if x * width > a[0].max(b[0]) + radius
                    || r * width < a[0].min(b[0]) - radius
                    || y * height > a[1].max(b[1]) + radius
                    || d * height < a[1].min(b[1]) - radius
                {
                    continue;
                }
                let key = (page, l.offset);
                if self.changes.get(&key) == Some(&-1) {
                    continue;
                }
                let mut last = scale(l.points[0]);
                if l.points.iter().any(|&pt| {
                    let next = scale(pt);
                    let h = hit(
                        a,
                        b,
                        last,
                        next,
                        9. + l.width * width * weight as f32 / 200.,
                    );
                    last = next;
                    h
                }) {
                    self.prior.push((key, self.changes.insert(key, -1)));
                    changed = true;
                }
            }
        }
        self.sweep = Some((page, p));
        if event == 2 {
            self.finish();
        }
        changed
    }

    pub fn load(source: PathBuf, page_count: usize) -> io::Result<Self> {
        let saved = read(&source, page_count)?;
        Ok(Self {
            stamp: Some(source.metadata()?.modified()?),
            source,
            working: saved.clone(),
            saved,
            page_count,
            ..Default::default()
        })
    }

    pub fn begin(&mut self, copy: bool, title: &str) -> io::Result<PathBuf> {
        if self.target.is_some() || Some(self.source.metadata()?.modified()?) != self.stamp {
            return Err(io::Error::other("Reopen the note before editing."));
        }
        let original = self.source.clone();
        let name = Path::new(title)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let mut number = 1;
        let mut input = fs::File::open(&original)?;
        let (path, mut output) = loop {
            let path = if copy {
                let suffix = if number == 1 {
                    String::new()
                } else {
                    format!(" ({number})")
                };
                original.with_file_name(format!("{name} modified{suffix}.sdocx"))
            } else {
                if original.symlink_metadata()?.file_type().is_symlink()
                    || original.metadata()?.permissions().readonly()
                {
                    return Err(io::Error::other(
                        "Choose a copy for read-only files or links.",
                    ));
                }
                original.with_extension(format!(
                    "sdocx.{}.bak",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                ))
            };
            number += 1;
            if copy && sidecar(&path).try_exists()? {
                continue;
            }
            match fs::File::create_new(&path) {
                Ok(f) => break (path, f),
                Err(e) if copy && e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        if let Err(e) = io::copy(&mut input, &mut output).and_then(|_| output.sync_all()) {
            drop(output);
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        drop(output);
        let dest = if copy {
            path
        } else {
            self.source = path;
            original
        };
        self.stamp = Some(self.source.metadata()?.modified()?);
        self.destination_stamp = Some(dest.metadata()?.modified()?);
        self.target = Some(dest.clone());
        Ok(dest)
    }
    pub fn schedule(&mut self) {
        if self.target.is_some() {
            self.due = Some(std::time::Instant::now() + std::time::Duration::from_millis(650));
            self.error = None;
        }
    }
    pub fn pending_save(&self) -> bool {
        self.task.is_some() || self.due.is_some() || self.error.is_some()
    }
    pub fn autosave(
        &mut self,
        global: &std::collections::BTreeMap<i32, i32>,
        percent: i32,
        force: bool,
    ) -> Result<(), String> {
        if self.task.as_ref().is_some_and(|t| force || t.is_finished()) {
            match self
                .task
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Save worker stopped".into()))
            {
                Ok(stamp) => {
                    self.destination_stamp = Some(stamp);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if self.drag.is_some() && !force {
            return Ok(());
        }
        if self.task.is_some() {
            return Ok(());
        }
        if force && self.error.is_some() {
            self.schedule();
        }
        if self.due.is_none() || (!force && self.due.is_some_and(|t| t > std::time::Instant::now()))
        {
            return self.error.clone().map_or(Ok(()), Err);
        }
        let Some(dest) = self.target.clone() else {
            return Ok(());
        };
        self.due = None;
        let base = self.source.clone();
        let stamp = self.stamp;
        let expected = self.destination_stamp;
        let strokes = self
            .working
            .iter()
            .map(|l| writer::Stroke {
                page: l.page,
                rgb: l.rgb,
                width: l.width * percent as f32 / 100.,
                points: l.points.clone(),
            })
            .collect::<Vec<_>>();
        let mut changes = self.changes.clone();
        for (page, lines) in self.originals.iter().enumerate() {
            for l in lines {
                let key = (page, l.offset);
                let current = changes.get(&key).copied().unwrap_or(l.rgb);
                if let Some(&c) = global.get(&current) {
                    changes.insert(key, c);
                }
            }
        }
        let mut moves = writer::Moves::new();
        for (i, ((p, _), (off, rect))) in self.images.iter().zip(&self.saved_images).enumerate() {
            if self.deleted_photos.contains(&i) {
                moves.insert((p.page, *off), None);
            } else if p.rect != *rect {
                moves.insert((p.page, *off), Some(p.rect));
            }
        }
        let pictures = self
            .images
            .iter()
            .enumerate()
            .skip(self.saved_images.len())
            .filter(|(i, _)| !self.deleted_photos.contains(i))
            .map(|(_, (pic, _))| pic.clone())
            .collect::<Vec<_>>();
        let run = move || -> Result<std::time::SystemTime, String> {
            let modified = |p: &Path| {
                p.metadata()
                    .and_then(|m| m.modified())
                    .map_err(|e| e.to_string())
            };
            if Some(modified(&base)?) != stamp || Some(modified(&dest)?) != expected {
                return Err("File changed outside the reader".into());
            }
            writer::commit_scaled(&base, &dest, &strokes, &changes, &pictures, percent, &moves)
                .map_err(|e| e.to_string())?;
            modified(&dest)
        };
        if force {
            match run() {
                Ok(t) => {
                    self.destination_stamp = Some(t);
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(e.clone());
                    return Err(e);
                }
            }
        } else {
            self.task = Some(std::thread::spawn(run));
        }
        Ok(())
    }
}
#[path = "sdocx_write.rs"]
mod writer;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn erase_reopened_ink_and_restore_color() {
        let mut layer = Layer::default();
        layer.originals.push(
            (0..1000)
                .map(|offset| {
                    let y = offset as f32 / 1000.;
                    crate::worker::Original {
                        offset,
                        bounds: [0.2, y, 0.8, y],
                        alpha: 255,
                        width: 0.002,
                        rgb: 0,
                        points: vec![[0.2, y], [0.8, y]],
                    }
                })
                .collect(),
        );
        layer.changes.insert((0, 500), 0x00ff00);
        assert!(!layer.erase(0, [0.1, 0.5], 0, 1000., 2000., 100));
        assert!(layer.erase(0, [0.9, 0.5], 2, 1000., 2000., 100));
        assert_eq!(layer.changes[&(0, 500)], -1);
        assert!(!layer.changes.contains_key(&(0, 510)));
        layer.undo();
        assert_eq!(layer.changes.len(), 1);
        assert_eq!(layer.changes[&(0, 500)], 0x00ff00);
    }
    #[test]
    fn swept_erase_and_undo() {
        let mut layer = Layer::default();
        for page in [0, 1, 0] {
            layer.draw(Line {
                page,
                width: 3.,
                rgb: 0,
                points: vec![[0.2, 0.5], [0.8, 0.5]],
            });
        }
        let original = layer.working.clone();
        assert!(!layer.erase(0, [0.5, 0.1], 0, 800., 1000., 100));
        assert!(layer.erase(0, [0.5, 0.9], 2, 800., 1000., 100));
        assert_eq!(layer.working.len(), 1);
        assert_eq!(layer.working[0].page, 1);
        layer.undo();
        assert_eq!(layer.working, original);
        layer.undo();
        assert_eq!(layer.working.len(), 2);
        assert!(hit([2., 2.], [2., 2.], [2., 2.], [2., 2.], 1.));
        assert!(!hit([2., 2.], [2., 2.], [2., 7.], [2., 7.], 1.));
    }
}
