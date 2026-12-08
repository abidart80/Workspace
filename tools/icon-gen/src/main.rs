//! One-off Windows icon generator for Workspace.
//!
//! Rasterises `brand/My-Logo.svg` onto the app's charcoal background and writes
//! a multi-size PNG-compressed `brand/workspace.ico`. This crate is intentionally
//! separate from the app so its dependencies never slow down `cargo test`.
//!
//! Run from this folder:  cargo run --release

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use resvg::tiny_skia;
use resvg::usvg;

const SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];
const BG: (u8, u8, u8) = (0x17, 0x18, 0x20);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "../..".to_string()));
    let svg_path = root.join("brand").join("My-Logo.svg");
    let out_path = root.join("brand").join("workspace.ico");

    let svg = std::fs::read(&svg_path)?;
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default())?;

    let mut entries = Vec::with_capacity(SIZES.len());
    for &size in SIZES {
        entries.push((size, render_png(&tree, size)?));
    }

    write_ico(&out_path, &entries)?;
    println!(
        "wrote {} ({} bytes, {} sizes)",
        out_path.display(),
        std::fs::metadata(&out_path)?.len(),
        SIZES.len()
    );
    Ok(())
}

fn render_png(tree: &usvg::Tree, size: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let side = size as f32;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("could not allocate pixmap")?;

    // Charcoal rounded square so the white mark stays legible on any taskbar.
    let path = rounded_rect(side * 0.055, side * 0.055, side * 0.89, side * 0.89, side * 0.185);
    let paint = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(BG.0, BG.1, BG.2, 255)),
        anti_alias: true,
        ..Default::default()
    };
    pixmap.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );

    let pad = side * 0.19;
    let avail = side - pad * 2.0;
    let (tw, th) = (tree.size().width(), tree.size().height());
    let scale = (avail / tw).min(avail / th);
    let dx = (side - tw * scale) / 2.0;
    let dy = (side - th * scale) / 2.0;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(tree, transform, &mut pixmap.as_mut());

    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;

        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for pixel in pixmap.pixels() {
            let color = pixel.demultiply();
            rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
        }
        writer.write_image_data(&rgba)?;
    }
    Ok(bytes)
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish().expect("valid rounded rect")
}

fn write_ico_header(out: &mut impl Write, entries: &[(u32, Vec<u8>)]) -> std::io::Result<()> {
    out.write_all(&[0, 0, 1, 0])?;
    out.write_all(&(entries.len() as u16).to_le_bytes())?;
    let mut offset = 6 + 16 * entries.len() as u32;
    for (size, data) in entries {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.write_all(&[dim, dim, 0, 0])?;
        out.write_all(&1u16.to_le_bytes())?;
        out.write_all(&32u16.to_le_bytes())?;
        out.write_all(&(data.len() as u32).to_le_bytes())?;
        out.write_all(&offset.to_le_bytes())?;
        offset += data.len() as u32;
    }
    Ok(())
}

fn write_ico(path: &Path, entries: &[(u32, Vec<u8>)]) -> std::io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    write_ico_header(&mut out, entries)?;
    for (_, data) in entries {
        out.write_all(data)?;
    }
    out.flush()
}
