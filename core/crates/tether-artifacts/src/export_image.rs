use std::io::Write;

use flate2::{Compression, write::ZlibEncoder};

use crate::model::Artifact;
use crate::ooxml::xml_text;
use crate::payload::{ArtifactPayload, DataPayload, DesignElement};

pub(crate) fn svg(a: &Artifact) -> String {
    let ArtifactPayload::Design(payload) = &a.payload else {
        return String::new();
    };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\"><title>{}</title>",
        payload.width,
        payload.height,
        payload.width,
        payload.height,
        xml_text(&a.metadata.title)
    );
    for element in &payload.elements {
        out.push_str(&svg_element(element));
    }
    out.push_str("</svg>");
    out
}

fn svg_element(element: &DesignElement) -> String {
    let fill = xml_text(element.fill.as_deref().unwrap_or("#000000"));
    let x = element.x;
    let y = element.y;
    let width = element.width;
    let height = element.height;
    match element.kind.as_str() {
        "rect" => format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"{fill}\"/>"
        ),
        "ellipse" => format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{fill}\"/>",
            x + width / 2.0,
            y + height / 2.0,
            width / 2.0,
            height / 2.0
        ),
        "path" => format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{fill}\" stroke-width=\"3\"/>",
            xml_text(element.path.as_deref().unwrap_or_default())
        ),
        "text" => format!(
            "<text x=\"{x}\" y=\"{}\" fill=\"{fill}\">{}</text>",
            y + height,
            xml_text(element.text.as_deref().unwrap_or_default())
        ),
        "image" => format!(
            "<image x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" href=\"{}\"/>",
            xml_text(element.source.as_deref().unwrap_or_default())
        ),
        _ => String::new(),
    }
}
#[expect(
    clippy::excessive_nesting,
    reason = "bounded PNG rasterization walks saved elements"
)]
pub(crate) fn png(a: &Artifact) -> Vec<u8> {
    let (w, h) = match &a.payload {
        ArtifactPayload::Design(p) => (p.width.clamp(1, 4096), p.height.clamp(1, 4096)),
        _ => (640, 360),
    };
    let mut pixels = vec![255u8; w as usize * h as usize * 4];
    match &a.payload {
        ArtifactPayload::Design(design) => {
            for element in &design.elements {
                if matches!(element.kind.as_str(), "rect" | "ellipse") {
                    let color = png_color(element.fill.as_deref());
                    paint_element(&mut pixels, w, h, element, color);
                }
            }
        }
        ArtifactPayload::Data(data) => paint_chart(&mut pixels, w, h, data),
        _ => {}
    }
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for row in pixels.chunks_exact(w as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).ok();
    let data = enc.finish().unwrap_or_default();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, *b"IHDR", &ihdr);
    chunk(&mut out, *b"IDAT", &data);
    chunk(&mut out, *b"IEND", &[]);
    out
}

pub(crate) fn png_color(fill: Option<&str>) -> [u8; 4] {
    let Some(hex) = fill.and_then(|value| value.strip_prefix('#')) else {
        return [32, 32, 32, 255];
    };
    if !hex.is_ascii() || (hex.len() != 6 && hex.len() != 8) {
        return [32, 32, 32, 255];
    }
    let parsed = (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16))
        .collect::<Result<Vec<_>, _>>();
    let Ok(bytes) = parsed else {
        return [32, 32, 32, 255];
    };
    [bytes[0], bytes[1], bytes[2], *bytes.get(3).unwrap_or(&255)]
}

#[expect(
    clippy::excessive_nesting,
    reason = "pixel bounds and ellipse clipping stay in one raster loop"
)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "coordinates are clamped to a maximum 4096-pixel canvas before conversion"
)]
fn paint_element(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    element: &DesignElement,
    color: [u8; 4],
) {
    let x0 = element.x.floor().max(0.0) as u32;
    let y0 = element.y.floor().max(0.0) as u32;
    let x1 = (element.x + element.width)
        .ceil()
        .max(0.0)
        .min(width as f32) as u32;
    let y1 = (element.y + element.height)
        .ceil()
        .max(0.0)
        .min(height as f32) as u32;
    let centre_x = element.x + element.width / 2.0;
    let centre_y = element.y + element.height / 2.0;
    for y in y0.min(height)..y1 {
        for x in x0.min(width)..x1 {
            if element.kind == "ellipse" {
                let dx = (x as f32 + 0.5 - centre_x) / (element.width / 2.0).max(0.01);
                let dy = (y as f32 + 0.5 - centre_y) / (element.height / 2.0).max(0.01);
                if dx * dx + dy * dy > 1.0 {
                    continue;
                }
            }
            let position = (y as usize * width as usize + x as usize) * 4;
            pixels[position..position + 4].copy_from_slice(&color);
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "chart input is bounded to 32 rows and a 640-pixel image"
)]
fn paint_chart(pixels: &mut [u8], width: u32, height: u32, data: &DataPayload) {
    let Some(chart) = &data.chart else {
        return;
    };
    let Some(y_index) = data.columns.iter().position(|column| column == &chart.y) else {
        return;
    };
    let values: Vec<f64> = data
        .rows
        .iter()
        .take(32)
        .filter_map(|row| row.get(y_index)?.as_f64())
        .filter(|value| value.is_finite() && *value > 0.0)
        .collect();
    let maximum = values.iter().copied().fold(1.0, f64::max);
    for (index, value) in values.iter().enumerate() {
        let bar_width = 560.0 / values.len() as f32;
        let element = DesignElement {
            id: String::new(),
            kind: "rect".into(),
            x: 40.0 + index as f32 * bar_width + 3.0,
            y: 300.0 - (*value / maximum * 230.0) as f32,
            width: (bar_width - 6.0).max(1.0),
            height: (*value / maximum * 230.0) as f32,
            text: None,
            fill: None,
            path: None,
            source: None,
        };
        paint_element(pixels, width, height, &element, [100, 22, 93, 255]);
    }
}
#[expect(
    clippy::excessive_nesting,
    reason = "CRC calculation follows the PNG byte loop"
)]
fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend(
        u32::try_from(data.len())
            .expect("PNG chunks are bounded")
            .to_be_bytes(),
    );
    out.extend(kind);
    out.extend(data);
    let mut crc = 0xffff_ffffu32;
    for b in kind.iter().chain(data) {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend((!crc).to_be_bytes());
}
