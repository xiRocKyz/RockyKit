use crate::tools::positive_integer;
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, Stream, dictionary};
use std::{
    collections::{BTreeSet, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;
const MAX_IMAGE_PDF_BYTES: usize = 128 * 1024 * 1024;
const MAX_PAGES: usize = 4096;

pub(crate) fn cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    Ok(())
}

pub(crate) fn detail(error: impl std::fmt::Display) -> String {
    format!("PDF export failed. {error}")
}

pub fn margins(value: &str) -> Result<[f32; 4], String> {
    let invalid = "Enter one margin or four margins in points, in top, right, bottom, left order.";
    let mut values = Vec::new();
    for part in value.split(',').take(5) {
        let v = part.trim().parse::<f32>().map_err(|_| invalid)?;
        if !(0.0..=14400.0).contains(&v) {
            return Err(invalid.into());
        }
        values.push(v);
    }
    match values.as_slice() {
        &[v] => Ok([v; 4]),
        &[t, r, b, l] => Ok([t, r, b, l]),
        _ => Err(invalid.into()),
    }
}

pub fn selected_pages(selection: &str, last: u32) -> Result<BTreeSet<u32>, String> {
    let endpoint = |text: &str| {
        if text == "z" {
            Ok(last)
        } else {
            positive_integer(text, last, "Page number")
        }
    };
    let mut pages = BTreeSet::new();
    for part in selection.split(',') {
        let (start, end) = part.split_once('-').unwrap_or((part, part));
        let start = endpoint(start)?;
        let end = endpoint(end)?;
        if start.abs_diff(end) > MAX_PAGES as u32 {
            return Err("Select a smaller page range.".into());
        }
        pages.extend(start.min(end)..=start.max(end));
        if pages.len() > MAX_PAGES {
            return Err("Select fewer pages.".into());
        }
    }
    Ok(pages)
}

pub(crate) fn document(path: &Path) -> Result<Document, String> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(detail)?
        .take(MAX_PDF_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(detail)?;
    if data.len() as u64 > MAX_PDF_BYTES {
        return Err("PDF editing supports files up to 64 MiB.".into());
    }
    let doc = Document::load_mem_with_options(
        &data,
        LoadOptions::with_max_decompressed_size(64 * 1024 * 1024),
    )
    .map_err(detail)?;
    if doc.trailer.has(b"Encrypt") || doc.was_encrypted() {
        return Err("Unlock the PDF before editing.".into());
    }
    if contains_signature(&doc) {
        return Err("This PDF is digitally signed. Choose an unsigned copy.".into());
    }
    Ok(doc)
}

fn contains_signature(doc: &Document) -> bool {
    let mut pending: Vec<_> = doc.objects.values().collect();
    while let Some(object) = pending.pop() {
        match object {
            Object::Dictionary(dict) => {
                if dict.has(b"ByteRange") {
                    return true;
                }
                pending.extend(dict.iter().map(|(_, value)| value));
            }
            Object::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    false
}

// The PDF page tree allows geometry and resources to be inherited from ancestors.
pub(crate) fn inherited<'a>(
    doc: &'a Document,
    mut page: ObjectId,
    key: &[u8],
) -> Result<Option<&'a Object>, String> {
    let mut seen = HashSet::new();
    while seen.insert(page) && seen.len() <= 128 {
        let dict = doc.get_dictionary(page).map_err(detail)?;
        if let Ok(value) = dict.get(key) {
            let (_, value) = doc.dereference(value).map_err(detail)?;
            if !matches!(value, Object::Null) {
                return Ok(Some(value));
            }
        }
        match dict.get(b"Parent") {
            Ok(parent) => page = parent.as_reference().map_err(detail)?,
            Err(_) => return Ok(None),
        }
    }
    Err("Invalid PDF page hierarchy.".into())
}

fn rectangle(doc: &Document, object: &Object) -> Result<[f32; 4], String> {
    let values = object.as_array().map_err(detail)?;
    if values.len() != 4 {
        return Err("Invalid PDF page bounds.".into());
    }
    let mut bounds = [0.0; 4];
    for (destination, value) in bounds.iter_mut().zip(values) {
        *destination = doc
            .dereference(value)
            .map_err(detail)?
            .1
            .as_float()
            .map_err(detail)?;
        if !destination.is_finite() || destination.abs() > 10_000_000.0 {
            return Err("PDF page bounds exceed the supported range.".into());
        }
    }
    let [x0, y0, x1, y1] = bounds;
    Ok([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

pub(crate) struct Geometry {
    pub(crate) bounds: [f32; 4],
    rotation: i64,
    user_unit: f32,
}

impl Geometry {
    pub(crate) fn read(doc: &Document, page: ObjectId) -> Result<Self, String> {
        let media = rectangle(
            doc,
            inherited(doc, page, b"MediaBox")?.ok_or("Missing PDF page bounds.")?,
        )?;
        let mut bounds = media;
        if let Some(crop) = inherited(doc, page, b"CropBox")? {
            let crop = rectangle(doc, crop)?;
            bounds = [
                media[0].max(crop[0]),
                media[1].max(crop[1]),
                media[2].min(crop[2]),
                media[3].min(crop[3]),
            ];
        }
        let rotation = inherited(doc, page, b"Rotate")?
            .map(|value| value.as_i64().map_err(detail))
            .transpose()?
            .unwrap_or(0)
            .rem_euclid(360);
        let dictionary = doc.get_dictionary(page).map_err(detail)?;
        let user_unit = match dictionary.get(b"UserUnit") {
            Ok(value) => doc
                .dereference(value)
                .map_err(detail)?
                .1
                .as_float()
                .map_err(detail)?,
            Err(_) => 1.0,
        };
        if bounds[2] <= bounds[0]
            || bounds[3] <= bounds[1]
            || rotation % 90 != 0
            || !user_unit.is_finite()
            || !(0.01..=75000.0).contains(&user_unit)
        {
            return Err("Unsupported PDF page geometry.".into());
        }
        Ok(Self {
            bounds,
            rotation,
            user_unit,
        })
    }

    fn crop(&self, [top, right, bottom, left]: [f32; 4]) -> Result<[f32; 4], String> {
        let [l, b, r, t] = match self.rotation {
            90 => [top, left, bottom, right],
            180 => [right, top, left, bottom],
            270 => [bottom, right, top, left],
            _ => [left, bottom, right, top],
        }
        .map(|n| n / self.user_unit);
        let [x0, y0, x1, y1] = self.bounds;
        let cropped = [x0 + l, y0 + b, x1 - r, y1 - t];
        if (cropped[2] - cropped[0]) * self.user_unit < 1.0
            || (cropped[3] - cropped[1]) * self.user_unit < 1.0
        {
            return Err("Those margins leave no visible page area.".into());
        }
        Ok(cropped)
    }

    pub(crate) fn display_coordinates(&self) -> ([f32; 6], f32, f32) {
        let [x0, y0, x1, y1] = self.bounds;
        match self.rotation {
            90 => ([0., 1., -1., 0., x1, y0], y1 - y0, x1 - x0),
            180 => ([-1., 0., 0., -1., x1, y1], x1 - x0, y1 - y0),
            270 => ([0., -1., 1., 0., x0, y1], y1 - y0, x1 - x0),
            _ => ([1., 0., 0., 1., x0, y0], x1 - x0, y1 - y0),
        }
    }
}

fn stamp(
    doc: &mut Document,
    page: ObjectId,
    font: ObjectId,
    number: u32,
    geometry: &Geometry,
) -> Result<(), String> {
    let mut resources = match inherited(doc, page, b"Resources")? {
        Some(value) => value.as_dict().map_err(detail)?.clone(),
        None => Dictionary::new(),
    };
    let mut fonts = match resources.get(b"Font") {
        Ok(value) => doc
            .dereference(value)
            .map_err(detail)?
            .1
            .as_dict()
            .map_err(detail)?
            .clone(),
        Err(_) => Dictionary::new(),
    };
    let name = (0..=fonts.len())
        .map(|i| format!("RockyNumber{i}"))
        .find(|name| !fonts.has(name.as_bytes()))
        .ok_or("Could not allocate a page font.")?;
    fonts.set(name.as_bytes().to_vec(), Object::Reference(font));
    resources.set("Font", fonts);

    let ([a, b, c, d, e, f], width, height) = geometry.display_coordinates();
    let text = number.to_string();
    let size = 10.0 / geometry.user_unit;
    let text_width = text.len() as f32 * 0.556 * size;
    let x = (width - text_width) / 2.0;
    let y = 18.0 / geometry.user_unit;
    if x <= 0.0 || y + size >= height {
        return Err("A selected page is too small for a footer number.".into());
    }
    let footer = format!(
        "q\n{a} {b} {c} {d} {e:.6} {f:.6} cm\nBT\n/{name} {size:.7} Tf\n0 Tc 0 Tw 100 Tz 0 Ts 0 Tr 0 g\n1 0 0 1 {x:.6} {y:.6} Tm\n({text}) Tj\nET\nQ\n"
    );
    let mut original = match doc.get_dictionary(page).map_err(detail)?.get(b"Contents") {
        Ok(value) => match doc.dereference(value).map_err(detail)?.1 {
            Object::Array(items) => items.clone(),
            Object::Stream(_) if matches!(value, Object::Reference(_)) => vec![value.clone()],
            Object::Null => Vec::new(),
            _ => return Err("Unsupported PDF page content layout.".into()),
        },
        Err(_) => Vec::new(),
    };
    let mut contents = Vec::with_capacity(original.len() + 3);
    if !original.is_empty() {
        // Restore the default graphics state before adding the footer.
        let prefix = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
        let suffix = doc.add_object(Stream::new(Dictionary::new(), b"\nQ\n".to_vec()));
        contents.push(Object::Reference(prefix));
        contents.append(&mut original);
        contents.push(Object::Reference(suffix));
    }
    let overlay = doc.add_object(Stream::new(Dictionary::new(), footer.into_bytes()));
    contents.push(Object::Reference(overlay));
    let page = doc
        .get_object_mut(page)
        .and_then(Object::as_dict_mut)
        .map_err(detail)?;
    page.set("Resources", resources);
    page.set("Contents", Object::Array(contents));
    Ok(())
}

pub fn edit(
    id: &str,
    path: &Path,
    output: &Path,
    selection: &str,
    setting: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    cancelled(cancel)?;
    let mut doc = document(path)?;
    let pages: Vec<_> = doc.page_iter().take(MAX_PAGES + 1).collect();
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err("Choose a PDF with 1 to 4096 pages.".into());
    }
    let selection = selected_pages(selection, pages.len() as u32)?;
    match id {
        "pdf-crop" => {
            let margins = margins(setting)?;
            for page in selection {
                cancelled(cancel)?;
                let id = pages[page as usize - 1];
                let bounds = Geometry::read(&doc, id)?
                    .crop(margins)
                    .map_err(|err| format!("Page {page}. {err}"))?;
                let page = doc
                    .get_object_mut(id)
                    .and_then(Object::as_dict_mut)
                    .map_err(detail)?;
                page.set(
                    "CropBox",
                    Object::Array(bounds.into_iter().map(Object::Real).collect()),
                );
            }
        }
        "pdf-number" => {
            let start = positive_integer(setting, 999999, "Starting number")?;
            let font = doc.add_object(
                dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
            );
            for (offset, page) in selection.into_iter().enumerate() {
                cancelled(cancel)?;
                let id = pages[page as usize - 1];
                let geometry = Geometry::read(&doc, id)?;
                stamp(&mut doc, id, font, start + offset as u32, &geometry)?;
            }
        }
        _ => return Err("Unknown PDF editing operation.".into()),
    }
    cancelled(cancel)?;
    doc.save(output).map_err(detail)?;
    Ok(())
}

pub fn from_images(inputs: &[PathBuf], output: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let mut doc = Document::with_version("1.4");
    let pages = doc.new_object_id();
    let mut kids = Vec::with_capacity(inputs.len());
    let mut embedded_bytes = 0;
    for path in inputs {
        cancelled(cancel)?;
        let (image, _) = crate::images::decode(path, cancel)?;
        let rgb = crate::images::rgb_on_white(image, cancel)?;
        let (w, h) = rgb.dimensions();
        let mut stream = Stream::new(
            dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => w, "Height" => h,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8},
            rgb.into_raw(),
        );
        stream.compress().map_err(detail)?;
        embedded_bytes += stream.content.len();
        if embedded_bytes > MAX_IMAGE_PDF_BYTES {
            return Err("The images exceed the 128 MiB embedded data limit.".into());
        }
        let image = doc.add_object(stream);
        let points_per_pixel = (792.0 / w.max(h) as f32).min(0.75);
        let width = w as f32 * points_per_pixel;
        let height = h as f32 * points_per_pixel;
        let content = doc.add_object(Stream::new(
            Dictionary::new(),
            format!("q\n{width:.6} 0 0 {height:.6} 0 0 cm\n/Photo Do\nQ\n").into_bytes(),
        ));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), width.into(), height.into()],
            "Resources" => dictionary! {"XObject" => dictionary! {"Photo" => image}}, "Contents" => content
        });
        kids.push(Object::Reference(page));
    }
    doc.objects.insert(
        pages,
        dictionary! {"Type" => "Pages", "Count" => kids.len() as u32, "Kids" => kids}.into(),
    );
    let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages});
    doc.trailer.set("Root", catalog);
    cancelled(cancel)?;
    doc.save(output).map_err(detail)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_visual_edges_with_inherited_geometry() {
        let mut doc = Document::with_version("1.5");
        let tree = doc.add_object(dictionary! {
            "MediaBox" => vec![0.into(), 0.into(), 300.into(), 400.into()],
            "CropBox" => vec![10.into(), 20.into(), 290.into(), 380.into()],
            "Rotate" => 90
        });
        let page = doc.add_object(dictionary! {"Parent" => tree, "UserUnit" => 2});
        let geometry = Geometry::read(&doc, page).unwrap();
        assert_eq!(
            geometry.crop([24., 36., 30., 18.]).unwrap(),
            [22., 29., 275., 362.]
        );
        let (matrix, width, height) = geometry.display_coordinates();
        assert_eq!(matrix, [0., 1., -1., 0., 290., 20.]);
        assert_eq!((width, height), (360., 280.));
        assert!(geometry.crop([600.; 4]).is_err());
        assert!(margins("NaN").is_err());
        assert!(margins("1,2,3").is_err());
    }

    #[test]
    fn selection_is_unique_document_order_and_signature_is_detected() {
        assert_eq!(
            selected_pages("3,2-1,z,2", 4)
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert!(selected_pages("2-9", 4).is_err());
        let mut doc = Document::with_version("1.5");
        doc.add_object(dictionary! {"V" => dictionary! {"Type" => "Sig", "ByteRange" => Object::Array(vec![])}});
        assert!(contains_signature(&doc));
    }
}
