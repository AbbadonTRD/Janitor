//! Icons as PNG, from programs, icon files and Store apps.

use crate::classify::{place, Files, Place};
use crate::command::split;
use crate::location::clean;
use crate::model::Program;
use crate::storage::{Icon, Plate};
use std::path::{Path, PathBuf};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO};

const SIZE: i32 = 48;
const LARGEST_PNG: u64 = 2 << 20;

/// Where the icon of a program should come from.
pub fn source(p: &Program) -> Option<String> {
    p.icon_source.clone().or_else(|| {
        let file = clean(&split(p.command.as_deref()?)?.file)?;
        let name = file.rsplit('\\').next()?.to_ascii_lowercase();
        (!matches!(name.as_str(), "msiexec.exe" | "rundll32.exe" | "cmd.exe")).then_some(file)
    })
}

/// Loads `C:\app.exe`, `C:\app.exe,3` or a picture. Never touches a network path.
pub fn load(source: &str, files: &dyn Files) -> Option<Icon> {
    let (file, index) = match source.rsplit_once(',') {
        Some((file, index)) => match index.trim().parse() {
            Ok(index) => (file, index),
            Err(_) => (source, 0),
        },
        None => (source, 0),
    };
    let file = clean(file)?;
    let is_png = file.to_ascii_lowercase().ends_with(".png");
    match place(&file, files) {
        Place::Here if is_png => from_png(Path::new(&file)),
        Place::Here => from_program(&file, index),
        Place::Gone if is_png => from_png(&scaled(Path::new(&file))?),
        _ => None,
    }
}

/// `Logo.png` of a Store app often only exists as `Logo.scale-200.png`.
fn scaled(file: &Path) -> Option<PathBuf> {
    let start = format!("{}.", file.file_stem()?.to_str()?.to_lowercase());
    let mut found: Vec<(u32, PathBuf)> = std::fs::read_dir(file.parent()?)
        .ok()?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.to_lowercase();
            let variant = name.strip_prefix(&start)?.strip_suffix(".png")?;
            let size = variant.strip_prefix("scale-").or_else(|| variant.strip_prefix("targetsize-"))?;
            Some((size.parse().ok()?, path))
        })
        .collect();
    found.sort();
    let sharp = found.iter().position(|(size, _)| *size >= 200);
    let index = sharp.or(found.len().checked_sub(1))?;
    Some(found.swap_remove(index).1)
}

fn from_png(file: &Path) -> Option<Icon> {
    if std::fs::metadata(file).ok()?.len() > LARGEST_PNG {
        return None;
    }
    let png = std::fs::read(file).ok()?;
    let rgba = decode(&png)?;
    Some(Icon { plate: plate(&rgba), png })
}

fn decode(png: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    data.truncate(info.buffer_size());
    Some(match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => data.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    })
}

fn encode(rgba: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(png)
}

fn from_program(file: &str, index: i32) -> Option<Icon> {
    let mut path = [0u16; 260];
    let wide: Vec<u16> = file.encode_utf16().collect();
    path.get_mut(..wide.len()).filter(|_| wide.len() < 260)?.copy_from_slice(&wide);
    let mut icons = [HICON::default()];
    // SAFETY: the path is terminated, and every icon we receive is destroyed once.
    let rgba = unsafe {
        PrivateExtractIconsW(&path, index, SIZE, SIZE, Some(&mut icons), None, 0);
        if icons[0].is_invalid() {
            return None;
        }
        let rgba = pixels(icons[0]);
        let _ = DestroyIcon(icons[0]);
        rgba?
    };
    Some(Icon { png: encode(&rgba)?, plate: plate(&rgba) })
}

/// SAFETY: `icon` must be a valid icon.
unsafe fn pixels(icon: HICON) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    GetIconInfo(icon, &mut info).ok()?;
    let screen = CreateCompatibleDC(None);
    let read = |bitmap: HBITMAP| {
        let mut format = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE, // first row on top
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
        let target = Some(data.as_mut_ptr().cast());
        let rows = GetDIBits(screen, bitmap, 0, SIZE as u32, target, &mut format, DIB_RGB_COLORS);
        (rows == SIZE).then_some(data)
    };
    let color = if info.hbmColor.is_invalid() { None } else { read(info.hbmColor) };
    let mask = read(info.hbmMask);
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());
    let _ = DeleteDC(screen);
    let mut data = color?;
    let has_alpha = data.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    for (i, point) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        point.swap(0, 2); // Windows stores blue first
        if !has_alpha {
            // Old icons have a separate mask, white means transparent.
            point[3] = if mask.as_ref().is_some_and(|m| m[i * 4] != 0) { 0 } else { 255 };
        }
    }
    Some(data)
}

/// Icons that are nearly all white or black disappear on some backgrounds.
pub fn plate(rgba: &[u8]) -> Plate {
    let (mut covered, mut bright, mut dark) = (0, 0, 0);
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 100) {
        let light = 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
        covered += 1;
        bright += usize::from(light > 205.0);
        dark += usize::from(light < 60.0);
    }
    let points = rgba.len() / 4;
    let most = |count: usize| count * 10 > covered * 7;
    if covered == 0 || covered * 5 >= points * 4 {
        Plate::None
    } else if most(bright) {
        Plate::White
    } else if most(dark) {
        Plate::Black
    } else {
        Plate::None
    }
}
