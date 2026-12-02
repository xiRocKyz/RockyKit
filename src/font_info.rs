use serde_json::{Value, json};
use std::{
    fs::File,
    io::{BufWriter, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use ttf_parser::{Face, name_id};

const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;
const MAX_FACES: u32 = 64;
const MAX_AXES: usize = 64;

fn font_name(face: &Face<'_>, ids: &[u16]) -> Option<String> {
    // Prefer US English when present, then use the first Unicode record for the name.
    for &id in ids {
        let mut names = face
            .names()
            .into_iter()
            .filter(|name| name.name_id == id && name.is_unicode() && name.name.len() <= 4096);
        let english = names.clone().find(|name| name.language_id == 0x0409);
        if let Some(name) = english
            .and_then(|name| name.to_string())
            .or_else(|| names.find_map(|name| name.to_string()))
        {
            return Some(name.chars().filter(|ch| !ch.is_control()).collect());
        }
    }
    None
}

fn cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Export cancelled.".into())
    } else {
        Ok(())
    }
}

fn describe(
    data: &[u8],
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<Value, String> {
    let collection = data.starts_with(b"ttcf");
    let count = if collection {
        ttf_parser::fonts_in_collection(data).ok_or("Invalid font collection header.")?
    } else {
        1
    };
    if !(1..=MAX_FACES).contains(&count) {
        return Err("Choose a font collection with 1 to 64 faces.".into());
    }
    let mut faces = Vec::with_capacity(count as usize);
    for index in 0..count {
        cancelled(cancel)?;
        let face = Face::parse(data, index)
            .map_err(|error| format!("Could not read font face {}. {error}", index + 1))?;
        let axes = face.variation_axes();
        if axes.len() as usize > MAX_AXES {
            return Err("A font face exceeds the 64-axis limit.".into());
        }
        let axes = axes
            .into_iter()
            .map(|axis| {
                json!({
                    "tag": axis.tag.to_string(),
                    "name": font_name(&face, &[axis.name_id]),
                    "minimum": axis.min_value,
                    "default": axis.def_value,
                    "maximum": axis.max_value,
                    "hidden": axis.hidden,
                })
            })
            .collect::<Vec<_>>();
        let names = json!({
            "family": font_name(&face, &[name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]),
            "subfamily": font_name(&face, &[name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY]),
            "full": font_name(&face, &[name_id::FULL_NAME]),
            "postscript": font_name(&face, &[name_id::POST_SCRIPT_NAME]),
            "version": font_name(&face, &[name_id::VERSION]),
        });
        let metrics = json!({
            "units_per_em": face.units_per_em(),
            "ascender": face.ascender(),
            "descender": face.descender(),
            "line_gap": face.line_gap(),
            "x_height": face.x_height(),
            "cap_height": face.capital_height(),
        });
        faces.push(json!({
            "index": index,
            "names": names,
            "glyph_count": face.number_of_glyphs(),
            "weight_class": face.weight().to_number(),
            "width_class": face.width().to_number(),
            "italic": face.is_italic(),
            "monospaced": face.is_monospaced(),
            "metrics": metrics,
            "variation_axes": axes,
        }));
        progress(((index + 1) * 95 / count) as i32);
    }
    Ok(json!({ "collection": collection, "faces": faces }))
}

pub fn export(
    source: &Path,
    output: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(i32),
) -> Result<(), String> {
    cancelled(cancel)?;
    let mut bytes = Vec::new();
    let io = |err: std::io::Error| err.to_string();
    File::open(source)
        .map_err(io)?
        .take(MAX_FONT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return Err("Choose a font file up to 32 MiB.".into());
    }
    let report = describe(&bytes, cancel, progress)?;
    cancelled(cancel)?;
    let mut file = BufWriter::new(File::create(output).map_err(io)?);
    serde_json::to_writer_pretty(&mut file, &report).map_err(|err| err.to_string())?;
    file.write_all(b"\n").and_then(|_| file.flush()).map_err(io)
}
