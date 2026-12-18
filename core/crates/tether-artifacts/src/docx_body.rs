use std::collections::HashMap;

use crate::docx_parts::{LIST_LEVELS, ListKind, NumberingState};
use crate::md_blocks::{Block, parse_blocks};
use crate::md_inline::Inline;
use crate::ooxml::{allowed_link_target, xml_text};

pub(crate) struct DocumentBody {
    pub(crate) xml: String,
    pub(crate) links: Vec<String>,
    pub(crate) numbering: NumberingState,
}

struct BodyWriter {
    xml: String,
    links: LinkState,
    numbering: NumberingState,
    current_list: Option<(ListKind, u32)>,
}

struct LinkState {
    urls: Vec<String>,
    ids: HashMap<String, u32>,
}

impl LinkState {
    fn new() -> Self {
        Self {
            urls: Vec::new(),
            ids: HashMap::new(),
        }
    }

    fn id_for(&mut self, url: &str) -> String {
        if let Some(id) = self.ids.get(url) {
            return format!("rId{id}");
        }
        let id = u32::try_from(self.urls.len()).unwrap_or(u32::MAX) + 1;
        self.urls.push(url.to_owned());
        self.ids.insert(url.to_owned(), id);
        format!("rId{id}")
    }
}

pub(crate) fn render_body(text: &str) -> DocumentBody {
    let mut writer = BodyWriter::new();
    let blocks = parse_blocks(text);
    writer.write_blocks(&blocks);
    if writer.xml.is_empty() {
        writer.write_paragraph("Normal", &[], false);
    }
    DocumentBody {
        xml: writer.xml,
        links: writer.links.urls,
        numbering: writer.numbering,
    }
}

impl BodyWriter {
    fn new() -> Self {
        Self {
            xml: String::new(),
            links: LinkState::new(),
            numbering: NumberingState::default(),
            current_list: None,
        }
    }

    fn write_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.write_block(block);
        }
    }

    fn write_block(&mut self, block: &Block) {
        match block {
            Block::Heading { level, inlines } => self.write_heading(*level, inlines),
            Block::Paragraph(inlines) => self.write_styled_paragraph("Normal", inlines),
            Block::Quote(inlines) => self.write_styled_paragraph("Quote", inlines),
            Block::Rule => self.write_rule_block(),
            Block::Code { text, .. } => self.write_code_block(text),
            Block::Bullet { level, inlines } => self.write_list(ListKind::Bullet, *level, inlines),
            Block::Numbered { level, inlines, .. } => {
                self.write_list(ListKind::Numbered, *level, inlines);
            }
            Block::Table { header, rows } => self.write_table_block(header, rows),
        }
    }

    fn write_heading(&mut self, level: u8, inlines: &[Inline]) {
        self.current_list = None;
        self.write_paragraph(&format!("Heading{}", level.clamp(1, 6)), inlines, false);
    }

    fn write_styled_paragraph(&mut self, style: &str, inlines: &[Inline]) {
        self.current_list = None;
        self.write_paragraph(style, inlines, false);
    }

    fn write_rule_block(&mut self) {
        self.current_list = None;
        self.write_rule();
    }

    fn write_code_block(&mut self, text: &str) {
        self.current_list = None;
        self.write_code(text);
    }

    fn write_table_block(&mut self, header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>]) {
        self.current_list = None;
        self.write_table(header, rows);
    }

    #[expect(
        clippy::format_push_string,
        reason = "List paragraph XML is bounded by the Markdown body."
    )]
    fn write_list(&mut self, kind: ListKind, level: u8, inlines: &[Inline]) {
        let num_id = match self.current_list {
            Some((current, id)) if current == kind => id,
            _ => {
                let id = self.numbering.start(kind);
                self.current_list = Some((kind, id));
                id
            }
        };
        let ilvl = level.min(LIST_LEVELS - 1);
        self.xml.push_str(&format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{ilvl}\"/><w:numId w:val=\"{num_id}\"/></w:numPr><w:spacing w:after=\"60\"/></w:pPr>"));
        self.write_inlines(inlines, false);
        self.xml.push_str("</w:p>");
    }

    #[expect(
        clippy::format_push_string,
        reason = "Paragraph XML is bounded by the Markdown body."
    )]
    fn write_paragraph(&mut self, style: &str, inlines: &[Inline], bold: bool) {
        self.xml.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>"
        ));
        self.write_inlines(inlines, bold);
        self.xml.push_str("</w:p>");
    }

    fn write_rule(&mut self) {
        self.xml.push_str("<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"808080\"/></w:pBdr></w:pPr></w:p>");
    }

    fn write_code(&mut self, text: &str) {
        for line in text.split('\n') {
            self.xml.push_str(
                "<w:p><w:pPr><w:pStyle w:val=\"Code\"/></w:pPr><w:r><w:t xml:space=\"preserve\">",
            );
            self.xml.push_str(&xml_text(line));
            self.xml.push_str("</w:t></w:r></w:p>");
        }
    }

    fn write_inlines(&mut self, inlines: &[Inline], force_bold: bool) {
        for inline in inlines {
            self.write_inline(inline, force_bold);
        }
    }

    #[expect(
        clippy::format_push_string,
        reason = "Hyperlink XML is bounded by the Markdown body."
    )]
    fn write_inline(&mut self, inline: &Inline, force_bold: bool) {
        let Some(url) = inline.link.as_deref().and_then(allowed_link_target) else {
            self.write_run(inline, force_bold, false);
            return;
        };
        let id = self.links.id_for(url);
        self.xml.push_str(&format!("<w:hyperlink r:id=\"{id}\">"));
        self.write_run(inline, force_bold, true);
        self.xml.push_str("</w:hyperlink>");
    }

    fn write_run(&mut self, inline: &Inline, force_bold: bool, hyperlink: bool) {
        self.xml.push_str("<w:r>");
        self.write_run_properties(inline, force_bold, hyperlink);
        self.xml.push_str("<w:t xml:space=\"preserve\">");
        self.xml.push_str(&xml_text(&inline.text));
        self.xml.push_str("</w:t></w:r>");
    }

    fn write_run_properties(&mut self, inline: &Inline, force_bold: bool, hyperlink: bool) {
        if !(force_bold || inline.bold || inline.italic || inline.code || hyperlink) {
            return;
        }
        self.xml.push_str("<w:rPr>");
        if force_bold || inline.bold {
            self.xml.push_str("<w:b/>");
        }
        if inline.italic {
            self.xml.push_str("<w:i/>");
        }
        if inline.code {
            self.xml.push_str("<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/><w:shd w:val=\"clear\" w:fill=\"E7E6E6\"/>");
        }
        if hyperlink {
            self.xml.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        }
        self.xml.push_str("</w:rPr>");
    }

    #[expect(
        clippy::format_push_string,
        reason = "Table grid XML is bounded by the Markdown body."
    )]
    fn write_table(&mut self, header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>]) {
        let count = header.len().max(1);
        self.xml.push_str("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr><w:tblGrid>");
        for width in equal_widths(count) {
            self.xml.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
        }
        self.xml.push_str("</w:tblGrid>");
        self.write_table_row(header, true, count);
        for row in rows {
            self.write_table_row(row, false, count);
        }
        self.xml.push_str("</w:tbl>");
    }

    fn write_table_row(&mut self, cells: &[Vec<Inline>], header: bool, count: usize) {
        self.xml.push_str("<w:tr>");
        if header {
            self.xml.push_str("<w:trPr><w:tblHeader/></w:trPr>");
        }
        for index in 0..count {
            self.write_table_cell(cells.get(index), header);
        }
        self.xml.push_str("</w:tr>");
    }

    fn write_table_cell(&mut self, cell: Option<&Vec<Inline>>, header: bool) {
        self.xml.push_str("<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr><w:p><w:pPr><w:pStyle w:val=\"Normal\"/><w:spacing w:after=\"0\"/></w:pPr>");
        if let Some(cell) = cell {
            self.write_inlines(cell, header);
        }
        self.xml.push_str("</w:p></w:tc>");
    }
}

fn equal_widths(count: usize) -> Vec<usize> {
    let total = 11906 - 2 * 1440;
    let base = total / count;
    let remainder = total % count;
    (0..count)
        .map(|index| base + usize::from(index < remainder))
        .collect()
}
