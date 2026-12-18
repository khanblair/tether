use std::collections::HashMap;

use crate::deck::{DeckSlide, SlideLayout, parse_deck};
use crate::md_blocks::Block;
use crate::md_inline::Inline;
use crate::ooxml::{allowed_link_target, xml_text};

const DRAWING_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PRESENTATION_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) struct RenderedSlide {
    pub(crate) xml: String,
    pub(crate) relationships: String,
}

struct SlideWriter {
    links: LinkState,
    layout: u8,
}

struct LinkState {
    urls: Vec<String>,
    ids: HashMap<String, u32>,
}

#[derive(Clone, Copy)]
enum ParagraphStyle {
    Plain,
    Bullet(u8),
    Numbered(u8, u32),
    Quote,
    Heading,
    Code,
    Title(u32),
}

pub(crate) fn render_slides(text: &str) -> Result<Vec<RenderedSlide>, crate::ArtifactError> {
    parse_deck(text).map(|slides| slides.iter().map(render_slide).collect())
}

fn render_slide(slide: &DeckSlide) -> RenderedSlide {
    let layout = match slide.layout {
        SlideLayout::Title => 1,
        SlideLayout::Content => 2,
    };
    let mut writer = SlideWriter::new(layout);
    let title = writer.title_shape(slide.title.as_deref(), slide.layout);
    let body = writer.body_shape(slide);
    let subtitle = writer.subtitle_shape(slide);
    let xml = slide_xml(&title, &subtitle, &body);
    RenderedSlide {
        xml,
        relationships: writer.relationships(),
    }
}

impl SlideWriter {
    fn new(layout: u8) -> Self {
        Self {
            links: LinkState::new(),
            layout,
        }
    }

    fn title_shape(&mut self, title: Option<&[Inline]>, layout: SlideLayout) -> String {
        let size = match layout {
            SlideLayout::Title => 4400,
            SlideLayout::Content => 3600,
        };
        let body = title.map_or_else(
            || empty_title_paragraph(size),
            |inlines| paragraph(inlines, ParagraphStyle::Title(size), &mut self.links),
        );
        text_body(&body, false)
    }

    fn subtitle_shape(&mut self, slide: &DeckSlide) -> String {
        if slide.layout != SlideLayout::Title {
            return String::new();
        }
        let paragraphs = slide
            .blocks
            .first()
            .and_then(|block| match block {
                Block::Paragraph(inlines) => {
                    Some(paragraph(inlines, ParagraphStyle::Plain, &mut self.links))
                }
                _ => None,
            })
            .unwrap_or_else(empty_paragraph);
        placeholder(
            "3",
            "Subtitle 2",
            "subTitle",
            1,
            &text_body(&paragraphs, false),
        )
    }

    fn body_shape(&mut self, slide: &DeckSlide) -> String {
        if slide.layout != SlideLayout::Content {
            return String::new();
        }
        let mut paragraphs = String::new();
        for block in &slide.blocks {
            paragraphs.push_str(&block_xml(block, &mut self.links));
        }
        if paragraphs.is_empty() {
            paragraphs.push_str(&empty_paragraph());
        }
        placeholder(
            "3",
            "Content Placeholder 2",
            "body",
            1,
            &text_body(&paragraphs, true),
        )
    }

    #[expect(
        clippy::format_push_string,
        reason = "Slide relationships are bounded by the Markdown body."
    )]
    fn relationships(&self) -> String {
        let mut output = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout{}",
            self.layout
        );
        output.push_str(".xml\"/>");
        for (index, url) in self.links.urls.iter().enumerate() {
            output.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", index + 2, xml_text(url)));
        }
        output.push_str("</Relationships>");
        output
    }
}

impl LinkState {
    fn new() -> Self {
        Self {
            urls: Vec::new(),
            ids: HashMap::new(),
        }
    }

    fn id_for(&mut self, url: &str) -> u32 {
        if let Some(id) = self.ids.get(url) {
            return *id;
        }
        let id = u32::try_from(self.urls.len()).unwrap_or(u32::MAX - 1) + 2;
        self.urls.push(url.to_owned());
        self.ids.insert(url.to_owned(), id);
        id
    }
}

fn slide_xml(title: &str, subtitle: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sld xmlns:a=\"{DRAWING_NS}\" xmlns:r=\"{REL_NS}\" xmlns:p=\"{PRESENTATION_NS}\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title 1\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody>{title}</p:txBody></p:sp>{subtitle}{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
}

fn placeholder(id: &str, name: &str, kind: &str, index: u8, body: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"{kind}\" idx=\"{index}\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody>{body}</p:txBody></p:sp>"
    )
}

fn text_body(paragraphs: &str, autofit: bool) -> String {
    let body = if autofit {
        "<a:bodyPr wrap=\"square\"><a:normAutofit/></a:bodyPr>"
    } else {
        "<a:bodyPr/>"
    };
    format!("{body}<a:lstStyle/>{paragraphs}")
}

fn block_xml(block: &Block, links: &mut LinkState) -> String {
    match block {
        Block::Paragraph(inlines) => paragraph(inlines, ParagraphStyle::Plain, links),
        Block::Bullet { level, inlines } => {
            paragraph(inlines, ParagraphStyle::Bullet(*level), links)
        }
        Block::Numbered {
            level,
            number,
            inlines,
        } => paragraph(inlines, ParagraphStyle::Numbered(*level, *number), links),
        Block::Quote(inlines) => paragraph(inlines, ParagraphStyle::Quote, links),
        Block::Heading { inlines, .. } => paragraph(inlines, ParagraphStyle::Heading, links),
        Block::Code { text, .. } => code_block(text, links),
        Block::Table { header, rows } => table_block(header, rows, links),
        Block::Rule => String::new(),
    }
}

#[expect(
    clippy::format_push_string,
    reason = "Paragraph XML is bounded by the Markdown body."
)]
fn paragraph(inlines: &[Inline], style: ParagraphStyle, links: &mut LinkState) -> String {
    let mut output = String::from("<a:p>");
    output.push_str(&paragraph_properties(style));
    for inline in inlines {
        output.push_str(&run(inline, style, links));
    }
    output.push_str(&format!(
        "<a:endParaRPr lang=\"en-US\" sz=\"{}\"/>",
        size_for(style)
    ));
    output.push_str("</a:p>");
    output
}

fn paragraph_properties(style: ParagraphStyle) -> String {
    match style {
        ParagraphStyle::Bullet(level) => format!(
            "<a:pPr lvl=\"{}\"><a:buChar char=\"&#8226;\"/></a:pPr>",
            level.min(1)
        ),
        ParagraphStyle::Numbered(level, number) => {
            let start = if number == 1 {
                String::new()
            } else {
                format!(" startAt=\"{number}\"")
            };
            format!(
                "<a:pPr lvl=\"{}\"><a:buAutoNum type=\"arabicPeriod\"{start}/></a:pPr>",
                level.min(1)
            )
        }
        ParagraphStyle::Quote => {
            "<a:pPr marL=\"457200\" indent=\"-228600\"><a:buNone/></a:pPr>".into()
        }
        ParagraphStyle::Title(_) => "<a:pPr/>".into(),
        ParagraphStyle::Plain | ParagraphStyle::Heading | ParagraphStyle::Code => {
            "<a:pPr><a:buNone/></a:pPr>".into()
        }
    }
}

#[expect(
    clippy::format_push_string,
    reason = "Run XML is bounded by the Markdown body."
)]
fn run(inline: &Inline, style: ParagraphStyle, links: &mut LinkState) -> String {
    let bold = inline.bold || matches!(style, ParagraphStyle::Heading);
    let italic = inline.italic || matches!(style, ParagraphStyle::Quote);
    let code = inline.code || matches!(style, ParagraphStyle::Code);
    let mut properties = format!(
        "<a:rPr lang=\"en-US\" sz=\"{}\"",
        if code { 1600 } else { size_for(style) }
    );
    if bold {
        properties.push_str(" b=\"1\"");
    }
    if italic {
        properties.push_str(" i=\"1\"");
    }
    properties.push('>');
    if code {
        properties.push_str("<a:latin typeface=\"Consolas\"/>");
    }
    if let Some(url) = inline.link.as_deref().and_then(allowed_link_target) {
        let id = links.id_for(url);
        properties.push_str(&format!("<a:hlinkClick r:id=\"rId{id}\"/>"));
    }
    format!(
        "<a:r>{properties}</a:rPr><a:t>{}</a:t></a:r>",
        xml_text(&inline.text)
    )
}

fn code_block(text: &str, links: &mut LinkState) -> String {
    text.split('\n')
        .map(|line| {
            paragraph(
                &[Inline {
                    text: line.to_owned(),
                    bold: false,
                    italic: false,
                    code: true,
                    link: None,
                }],
                ParagraphStyle::Code,
                links,
            )
        })
        .collect()
}

fn table_block(header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], links: &mut LinkState) -> String {
    let mut output = table_row(header, links);
    for row in rows {
        output.push_str(&table_row(row, links));
    }
    output
}

fn table_row(cells: &[Vec<Inline>], links: &mut LinkState) -> String {
    let mut inlines = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            inlines.push(Inline {
                text: " | ".into(),
                bold: false,
                italic: false,
                code: false,
                link: None,
            });
        }
        inlines.extend(cell.iter().cloned());
    }
    paragraph(&inlines, ParagraphStyle::Plain, links)
}

fn empty_paragraph() -> String {
    "<a:p><a:pPr><a:buNone/></a:pPr><a:endParaRPr lang=\"en-US\" sz=\"2400\"/></a:p>".into()
}

fn empty_title_paragraph(size: u32) -> String {
    format!("<a:p><a:pPr/><a:endParaRPr lang=\"en-US\" sz=\"{size}\"/></a:p>")
}

fn size_for(style: ParagraphStyle) -> u32 {
    match style {
        ParagraphStyle::Bullet(level) | ParagraphStyle::Numbered(level, _) => {
            if level == 0 {
                2400
            } else {
                2000
            }
        }
        ParagraphStyle::Code => 1600,
        ParagraphStyle::Plain | ParagraphStyle::Quote | ParagraphStyle::Heading => 2400,
        ParagraphStyle::Title(size) => size,
    }
}
