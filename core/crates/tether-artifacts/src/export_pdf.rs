use crate::export::markdown;
use crate::export_image::png_color;
use crate::model::Artifact;
use crate::payload::{ArtifactPayload, Slide};

#[expect(
    clippy::too_many_lines,
    reason = "PDF object offsets and page references are assembled together"
)]
#[expect(
    clippy::format_push_string,
    reason = "PDF pages are bounded by the saved artifact"
)]
pub(crate) fn pdf(a: &Artifact) -> String {
    let is_deck = matches!(&a.payload, ArtifactPayload::Slides(_));
    let pages: Vec<String> = match &a.payload {
        ArtifactPayload::Slides(payload) => payload.slides.iter().map(pdf_slide_content).collect(),
        ArtifactPayload::Docs(_) => {
            let lines = std::iter::once(a.metadata.title.clone())
                .chain(markdown(a).lines().map(str::to_owned))
                .collect::<Vec<_>>();
            lines.chunks(28).map(pdf_page_content).collect()
        }
        _ => vec![pdf_page_content(std::slice::from_ref(&a.metadata.title))],
    };
    let mut out = "%PDF-1.4\n".to_string();
    let mut offsets = vec![0usize];
    let mut objs = Vec::new();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids = (0..pages.len())
        .map(|index| format!("{} 0 R", 4 + index * 2))
        .collect::<Vec<_>>()
        .join(" ");
    objs.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids,
        pages.len()
    ));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for (index, content) in pages.iter().enumerate() {
        let media_box = if is_deck {
            "0 0 1280 720"
        } else {
            "0 0 612 792"
        };
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [{media_box}] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>",
            5 + index * 2
        ));
        objs.push(format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        ));
    }
    for (i, obj) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{}\nendobj\n", i + 1, obj));
    }
    let x = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objs.len() + 1
    ));
    for o in offsets.iter().skip(1) {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF",
        objs.len() + 1,
    ));
    out
}
#[expect(
    clippy::format_push_string,
    reason = "slide drawing commands are appended to a bounded page"
)]
fn pdf_slide_content(slide: &Slide) -> String {
    let mut output = String::from("1 1 1 rg 0 0 1280 720 re f\n0 0 0 rg\n");
    output.push_str(&format!(
        "BT /F1 32 Tf 40 670 Td ({}) Tj ET\n",
        pdf_escape(&slide.title)
    ));
    for (index, line) in slide.body.iter().take(8).enumerate() {
        output.push_str(&format!(
            "BT /F1 20 Tf 40 {} Td ({}) Tj ET\n",
            620 - index * 28,
            pdf_escape(line)
        ));
    }
    for element in &slide.elements {
        let color = png_color(element.fill.as_deref());
        output.push_str(&format!(
            "{:.3} {:.3} {:.3} rg\n",
            f32::from(color[0]) / 255.0,
            f32::from(color[1]) / 255.0,
            f32::from(color[2]) / 255.0
        ));
        let x = element.x;
        let y = 720.0 - element.y - element.height;
        match element.kind.as_str() {
            "rect" => output.push_str(&format!(
                "{x} {y} {} {} re f\n",
                element.width, element.height
            )),
            "ellipse" => {
                let rx = element.width / 2.0;
                let ry = element.height / 2.0;
                let cx = x + rx;
                let cy = y + ry;
                let k = 0.552_284_8;
                output.push_str(&format!("{} {cy} m {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c f\n",
                    cx + rx, cx + rx, cy + k*ry, cx + k*rx, cy + ry, cy + ry,
                    cx - k*rx, cy + ry, cx - rx, cy + k*ry, cx - rx,
                    cx - rx, cy - k*ry, cx - k*rx, cy - ry, cy - ry,
                    cx + k*rx, cy - ry, cx + rx, cy - k*ry, cx + rx));
            }
            "text" => output.push_str(&format!(
                "BT /F1 24 Tf {x} {y} Td ({}) Tj ET\n",
                pdf_escape(element.text.as_deref().unwrap_or_default())
            )),
            _ => {}
        }
    }
    output
}
fn pdf_page_content(lines: &[String]) -> String {
    let mut out = String::from("BT /F1 16 Tf 72 720 Td ");
    for (index, line) in lines.iter().take(28).enumerate() {
        if index != 0 {
            out.push_str("0 -24 Td ");
        }
        out.push('(');
        out.push_str(&pdf_escape(line));
        out.push_str(") Tj ");
    }
    out.push_str("ET");
    out
}
fn pdf_escape(s: &str) -> String {
    s.chars()
        .take(150)
        .map(|character| match character {
            '(' => "\\(".to_owned(),
            ')' => "\\)".to_owned(),
            '\\' => "\\\\".to_owned(),
            '\n' | '\r' => " ".to_owned(),
            character if character.is_ascii_graphic() || character == ' ' => character.to_string(),
            _ => "?".to_owned(),
        })
        .collect()
}
