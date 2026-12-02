use crate::pdf::{Geometry, cancelled, detail, document, inherited};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use std::{fmt::Write, path::Path, sync::atomic::AtomicBool};

const MAX_LEAVES: usize = 256;
const MAX_TOTAL_CONTENT: usize = 128 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Layout {
    Booklet,
    Grid { columns: usize, rows: usize },
}

impl Layout {
    pub fn grid(value: &str) -> Result<Self, String> {
        let (columns, rows) = match value.trim() {
            "2" => (2, 1),
            "4" => (2, 2),
            "6" => (3, 2),
            "9" => (3, 3),
            _ => return Err("Choose 2, 4, 6 or 9 pages per sheet.".into()),
        };
        Ok(Self::Grid { columns, rows })
    }
}

pub fn margin(value: &str) -> Result<f32, String> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| (0.0..=72.0).contains(v))
        .ok_or_else(|| "Enter a sheet margin between 0 and 72 points.".into())
}

fn sheet_order(pages: usize) -> impl Iterator<Item = [usize; 2]> {
    let padded = pages.next_multiple_of(4);
    (0..padded / 4).flat_map(move |sheet| {
        let offset = sheet * 2;
        [
            [padded - offset, 1 + offset],
            [2 + offset, padded - 1 - offset],
        ]
    })
}

fn make_form(
    doc: &mut Document,
    page: ObjectId,
    geometry: &Geometry,
    content: Vec<u8>,
) -> Result<ObjectId, String> {
    let resources = inherited(doc, page, b"Resources")?
        .map(|obj| obj.as_dict().map(Clone::clone))
        .transpose()
        .map_err(detail)?
        .unwrap_or_default();
    let mut form = dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "FormType" => 1,
        "BBox" => Object::Array(geometry.bounds.into_iter().map(Object::Real).collect()),
        "Resources" => resources,
    };
    if let Ok(group) = doc.get_dictionary(page).and_then(|dict| dict.get(b"Group")) {
        form.set("Group", group.clone());
    }
    let mut stream = Stream::new(form, content);
    stream.compress().map_err(detail)?;
    Ok(doc.add_object(stream))
}

pub fn export(
    source: &Path,
    destination: &Path,
    paper: &str,
    sheet: (Layout, &str),
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    cancelled(cancel)?;
    let (layout, sheet_margin) = sheet;
    let (short, long) = match paper {
        "0" => (595.2756_f32, 841.8898_f32),
        "1" => (612.0, 792.0),
        _ => return Err("Choose A4 or US Letter.".into()),
    };
    let (columns, rows) = match layout {
        Layout::Booklet => (2, 1),
        Layout::Grid { columns, rows } => (columns, rows),
    };
    let (width, height) = if columns > rows {
        (long, short)
    } else {
        (short, long)
    };
    let margin = margin(sheet_margin)?;
    let gutter = 12.0;
    let cell_width = (width - margin * 2.0 - gutter * (columns - 1) as f32) / columns as f32;
    let cell_height = (height - margin * 2.0 - gutter * (rows - 1) as f32) / rows as f32;

    let mut doc = document(source)?;
    let pages = doc.page_iter().take(MAX_LEAVES + 1).collect::<Vec<_>>();
    if pages.is_empty() || pages.len() > MAX_LEAVES {
        return Err("Choose a PDF with 1 to 256 pages.".into());
    }
    let tree = doc.new_object_id();
    let mut kids = Vec::new();
    let order: Vec<Vec<usize>> = match layout {
        Layout::Booklet => sheet_order(pages.len()).map(Vec::from).collect(),
        Layout::Grid { .. } => (1..=pages.len())
            .collect::<Vec<_>>()
            .chunks(columns * rows)
            .map(<[usize]>::to_vec)
            .collect(),
    };
    let count = order.len();
    let mut remaining = MAX_TOTAL_CONTENT;
    for (side, leaves) in order.into_iter().enumerate() {
        cancelled(cancel)?;
        let mut drawing = String::new();
        let mut xobjects = Dictionary::new();
        for (slot, leaf) in leaves.into_iter().enumerate() {
            let Some(&page) = pages.get(leaf - 1) else {
                continue;
            };
            let geometry = Geometry::read(&doc, page)?;
            let content = doc
                .get_page_content_with_limit(page, remaining.min(16 * 1024 * 1024))
                .map_err(detail)?;
            remaining = remaining
                .checked_sub(content.len())
                .ok_or("The imposed PDF exceeds the decoded content limit.")?;
            let form = make_form(&mut doc, page, &geometry, content)?;
            let name = format!("Page{}", slot + 1);
            xobjects.set(name.as_str(), form);
            let ([a, b, c, d, ox, oy], page_width, page_height) = geometry.display_coordinates();
            let scale = (cell_width / page_width).min(cell_height / page_height);
            let left = margin
                + (cell_width + gutter) * (slot % columns) as f32
                + (cell_width - page_width * scale) / 2.0;
            let bottom = margin
                + (cell_height + gutter) * (rows - 1 - slot / columns) as f32
                + (cell_height - page_height * scale) / 2.0;
            // Transpose the display-to-page rotation to map the form into the sheet.
            let (sx, sy, tx, ty) = (a * scale, c * scale, b * scale, d * scale);
            let x = left - (sx * ox + tx * oy);
            let y = bottom - (sy * ox + ty * oy);
            writeln!(
                drawing,
                "q\n{sx:.9} {sy:.9} {tx:.9} {ty:.9} {x:.6} {y:.6} cm\n/{name} Do\nQ"
            )
            .unwrap();
        }
        let stream = doc.add_object(Stream::new(Dictionary::new(), drawing.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => tree, "MediaBox" => vec![0.into(), 0.into(), width.into(), height.into()],
            "Resources" => dictionary! {"XObject" => xobjects}, "Contents" => stream,
        });
        kids.push(Object::Reference(page));
        progress(((side + 1) * 95 / count) as i32);
    }
    doc.objects.insert(
        tree,
        dictionary! {"Type" => "Pages", "Count" => kids.len() as u32, "Kids" => kids}.into(),
    );
    let root = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => tree});
    doc.trailer = dictionary! {"Root" => root};
    doc.prune_objects();
    cancelled(cancel)?;
    doc.save(destination).map_err(detail)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saddle_stitch_order_adds_blank_leaves_at_the_end() {
        assert_eq!(sheet_order(4).collect::<Vec<_>>(), [[4, 1], [2, 3]]);
        assert_eq!(
            sheet_order(5).collect::<Vec<_>>(),
            [[8, 1], [2, 7], [6, 3], [4, 5]]
        );
    }
}
