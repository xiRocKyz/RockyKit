use crate::{
    image_exports::placeholder_size,
    images::decode,
    tools::{positive_integer, rgb},
};
use image::{
    DynamicImage, ImageFormat, Rgba, RgbaImage,
    imageops::{self, FilterType},
};
use std::{
    cmp::Reverse,
    fmt::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy)]
pub enum Effect {
    Matte {
        size: (u32, u32),
        background: Rgba<u8>,
    },
    Watermark {
        position: usize,
        size: u32,
        opacity: u32,
    },
    Mask {
        shape: usize,
    },
    Dither {
        levels: u32,
    },
    Noise {
        monochrome: bool,
        amount: i32,
        seed: u64,
    },
    Palette {
        count: usize,
    },
    Simulate {
        kind: usize,
    },
}

impl Effect {
    pub fn parse(id: &str, a: &str, b: &str) -> Result<Option<Self>, String> {
        Ok(Some(match id {
            "image-matte" => {
                let background = if b.trim().eq_ignore_ascii_case("transparent") {
                    Rgba([0, 0, 0, 0])
                } else {
                    let [r, g, b] = rgb(b)?;
                    Rgba([r, g, b, 255])
                };
                Self::Matte {
                    size: placeholder_size(a)?,
                    background,
                }
            }
            "image-watermark" => {
                let (mode, size) = a
                    .split_once('|')
                    .ok_or("Choose a position and watermark size.")?;
                Self::Watermark {
                    position: preset(mode, 5)?,
                    size: positive_integer(size, 100, "Size")?,
                    opacity: positive_integer(b, 100, "Opacity")?,
                }
            }
            "image-mask" => Self::Mask {
                shape: preset(a, 3)?,
            },
            "image-dither" => Self::Dither {
                levels: [2, 4, 16][preset(a, 3)?],
            },
            "image-noise" => {
                let (mode, amount) = a.split_once('|').ok_or("Choose a noise mode and amount.")?;
                Self::Noise {
                    monochrome: preset(mode, 2)? == 0,
                    amount: positive_integer(amount, 100, "Amount")? as i32,
                    seed: b
                        .trim()
                        .parse()
                        .map_err(|_| "Enter a nonnegative whole-number seed up to 2^64 − 1.")?,
                }
            }
            "image-palette" => Self::Palette {
                count: positive_integer(a, 12, "Colours")? as usize,
            },
            "image-cvd" => Self::Simulate {
                kind: preset(a, MATRICES.len())?,
            },
            _ => return Ok(None),
        }))
    }

    pub fn export(
        self,
        sources: &[PathBuf],
        output: &Path,
        cancel: &AtomicBool,
        mut progress: impl FnMut(i32),
    ) -> Result<(), String> {
        let source = sources.first().ok_or("Choose a base image.")?;
        let (image, _) = decode(source, cancel)?;
        cancelled(cancel)?;
        progress(8);
        let mut pixels = match self {
            Self::Matte { size, background } => {
                let scaled = image
                    .resize(size.0, size.1, FilterType::Lanczos3)
                    .into_rgba8();
                let mut canvas = RgbaImage::from_pixel(size.0, size.1, background);
                let (x, y) = (
                    (size.0 - scaled.width()) / 2,
                    (size.1 - scaled.height()) / 2,
                );
                if background[3] == 0 {
                    imageops::replace(&mut canvas, &scaled, i64::from(x), i64::from(y));
                } else {
                    imageops::overlay(&mut canvas, &scaled, i64::from(x), i64::from(y));
                }
                canvas
            }
            Self::Mask { shape: 0 } => {
                let side = image.width().min(image.height());
                image
                    .crop_imm(
                        (image.width() - side) / 2,
                        (image.height() - side) / 2,
                        side,
                        side,
                    )
                    .into_rgba8()
            }
            _ => image.into_rgba8(),
        };

        match self {
            Self::Matte { .. } => {}
            Self::Watermark {
                position,
                size,
                opacity,
            } => {
                let mark = sources.get(1).ok_or("Choose a watermark image.")?;
                let (mark, _) = decode(mark, cancel)?;
                watermark(&mut pixels, mark, position, size, opacity, cancel)?;
            }
            Self::Mask { shape } => {
                let (rx, ry) = (
                    f64::from(pixels.width()) / 2.0,
                    f64::from(pixels.height()) / 2.0,
                );
                map_pixels(&mut pixels, cancel, &mut progress, |x, y, pixel| {
                    let mut inside = 0;
                    for dy in [0.25, 0.75] {
                        for dx in [0.25, 0.75] {
                            let x = (x as f64 + dx) / rx - 1.0;
                            let y = (y as f64 + dy) / ry - 1.0;
                            let distance = if shape == 2 {
                                x.abs() + y.abs()
                            } else {
                                x * x + y * y
                            };
                            inside += u16::from(distance <= 1.0);
                        }
                    }
                    pixel[3] = ((u16::from(pixel[3]) * inside + 2) / 4) as u8;
                })?;
            }
            Self::Dither { levels } => {
                map_pixels(&mut pixels, cancel, &mut progress, |x, y, pixel| {
                    let value = gray_level(*pixel, levels, x, y);
                    pixel.0[..3].fill(value);
                })?;
            }
            Self::Noise {
                monochrome,
                amount,
                mut seed,
            } => {
                map_pixels(&mut pixels, cancel, &mut progress, |_, _, pixel| {
                    let random = next_noise(&mut seed).to_le_bytes();
                    if pixel[3] == 0 {
                        return;
                    }
                    for (channel, value) in pixel.0[..3].iter_mut().enumerate() {
                        let byte = random[if monochrome { 0 } else { channel }];
                        let centered = i32::from(byte) * 2 - 255;
                        let delta = (centered * amount + 127 * centered.signum()) / 255;
                        *value = (i32::from(*value) + delta).clamp(0, 255) as u8;
                    }
                })?;
            }
            Self::Palette { count } => return palette(&pixels, count, output, cancel, progress),
            Self::Simulate { kind } => {
                let linear = std::array::from_fn::<_, 256, _>(|value| {
                    let encoded = value as f64 / 255.0;
                    if encoded <= 0.04045 {
                        encoded / 12.92
                    } else {
                        ((encoded + 0.055) / 1.055).powf(2.4)
                    }
                });
                let matrix = MATRICES[kind];
                map_pixels(&mut pixels, cancel, &mut progress, |_, _, pixel| {
                    let [r, g, b, _] = pixel.0.map(|value| linear[value as usize]);
                    for (dest, [x, y, z]) in pixel.0[..3].iter_mut().zip(matrix) {
                        let value = (r * x + g * y + b * z).clamp(0.0, 1.0);
                        let encoded = if value <= 0.0031308 {
                            12.92 * value
                        } else {
                            1.055 * value.powf(1.0 / 2.4) - 0.055
                        };
                        *dest = (encoded * 255.0).round() as u8;
                    }
                })?;
            }
        }
        cancelled(cancel)?;
        pixels
            .save_with_format(output, ImageFormat::Png)
            .map_err(|err| err.to_string())
    }
}

fn preset(value: &str, count: usize) -> Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|&mode| mode < count)
        .ok_or_else(|| "Choose a valid preset.".into())
}

fn cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    Ok(())
}

fn map_pixels(
    image: &mut RgbaImage,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(i32),
    mut apply: impl FnMut(usize, usize, &mut Rgba<u8>),
) -> Result<(), String> {
    let height = image.height() as usize;
    let mut last = 8;
    for (y, row) in image.rows_mut().enumerate() {
        cancelled(cancel)?;
        for (x, pixel) in row.enumerate() {
            apply(x, y, pixel);
        }
        let percent = 8 + (87 * (y + 1) / height) as i32;
        if percent - last >= 4 {
            progress(percent);
            last = percent;
        }
    }
    Ok(())
}

fn watermark(
    canvas: &mut RgbaImage,
    mark: DynamicImage,
    position: usize,
    size: u32,
    opacity: u32,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let (width, height) = canvas.dimensions();
    let inset = width.min(height) * 3 / 100;
    let fit = |length: u32| ((length - 2 * inset) * size / 100).max(1);
    let mut mark = mark
        .resize(fit(width), fit(height), FilterType::Lanczos3)
        .into_rgba8();
    for row in mark.rows_mut() {
        cancelled(cancel)?;
        for pixel in row {
            pixel[3] = ((u32::from(pixel[3]) * opacity + 50) / 100) as u8;
        }
    }
    let (right, bottom) = (width - mark.width() - inset, height - mark.height() - inset);
    let (x, y) = match position {
        0 => (right, bottom),
        1 => (inset, bottom),
        2 => (right, inset),
        3 => (inset, inset),
        _ => ((width - mark.width()) / 2, (height - mark.height()) / 2),
    };
    imageops::overlay(canvas, &mark, i64::from(x), i64::from(y));
    Ok(())
}

fn gray_level(pixel: Rgba<u8>, levels: u32, x: usize, y: usize) -> u8 {
    const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let [r, g, b, _] = pixel.0.map(u32::from);
    let luma = (299 * r + 587 * g + 114 * b + 500) / 1000;
    let scaled = luma * (levels - 1);
    let threshold = (2 * BAYER[y % 4][x % 4] + 1) * 255;
    let index = scaled / 255 + u32::from(scaled % 255 * 32 > threshold);
    ((index * 255 + (levels - 1) / 2) / (levels - 1)) as u8
}

fn next_noise(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let value = (*state ^ (*state >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94D049BB133111EB);
    value ^ (value >> 31)
}

#[derive(Clone, Default)]
struct ColourBin {
    weight: u64,
    sum: [u64; 3],
}

fn palette(
    pixels: &RgbaImage,
    count: usize,
    output: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    let mut bins = vec![ColourBin::default(); 32 * 32 * 32];
    for row in pixels.rows() {
        cancelled(cancel)?;
        for pixel in row {
            let [red, green, blue, alpha] = pixel.0.map(u64::from);
            let index = ((red >> 3) << 10) | ((green >> 3) << 5) | (blue >> 3);
            let bin = &mut bins[index as usize];
            bin.weight += alpha;
            for (sum, value) in bin.sum.iter_mut().zip([red, green, blue]) {
                *sum += value * alpha;
            }
        }
    }
    progress(80);
    // Sort by weighted coverage. Stable ties start from the original RGB-bin order.
    bins.sort_by_key(|bin| Reverse(bin.weight));
    let mut colours = Vec::<[u8; 3]>::new();
    for bin in bins.into_iter().take_while(|bin| bin.weight != 0) {
        let candidate = bin
            .sum
            .map(|sum| ((sum + bin.weight / 2) / bin.weight) as u8);
        if colours.iter().all(|colour| {
            colour
                .iter()
                .zip(candidate)
                .map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2))
                .sum::<i32>()
                >= 32 * 32
        }) {
            colours.push(candidate);
            if colours.len() == count {
                break;
            }
        }
    }
    if colours.is_empty() {
        return Err("The image has no visible pixels.".into());
    }
    let mut list = String::new();
    for [r, g, b] in colours {
        writeln!(list, "#{r:02X}{g:02X}{b:02X}").unwrap();
    }
    cancelled(cancel)?;
    std::fs::write(output, list).map_err(|err| err.to_string())
}

// Full-severity matrices from Machado, Oliveira & Fernandes (2009), in linear sRGB.
const MATRICES: [[[f64; 3]; 3]; 3] = [
    [
        [0.152286, 1.052583, -0.204868],
        [0.114503, 0.786281, 0.099216],
        [-0.003882, -0.048116, 1.051998],
    ],
    [
        [0.367322, 0.860646, -0.227968],
        [0.280085, 0.672501, 0.047413],
        [-0.011820, 0.042940, 0.968881],
    ],
    [
        [1.255528, -0.076749, -0.178779],
        [-0.078411, 0.930809, 0.147602],
        [0.004733, 0.691367, 0.303900],
    ],
];
