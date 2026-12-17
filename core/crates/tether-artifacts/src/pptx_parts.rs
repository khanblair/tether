use crate::ooxml::xml_text;
use crate::pptx_theme::{master_text_styles, subtitle_layout_style, title_layout_style};

const DRAWING_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PRESENTATION_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[expect(
    clippy::format_push_string,
    reason = "Package metadata is assembled from fixed XML fragments."
)]
pub(crate) fn content_types(slide_count: usize) -> String {
    let mut output = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    );
    output.push_str("<Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/presProps.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presProps+xml\"/><Override PartName=\"/ppt/viewProps.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml\"/><Override PartName=\"/ppt/tableStyles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/>");
    for number in 1..=slide_count {
        output.push_str(&format!("<Override PartName=\"/ppt/slides/slide{number}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
    }
    output.push_str("<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>");
    output
}

pub(crate) fn root_relationships() -> String {
    relationships(&[
        (
            "rId1",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
            "ppt/presentation.xml",
        ),
        (
            "rId2",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            "docProps/core.xml",
        ),
        (
            "rId3",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
            "docProps/app.xml",
        ),
    ])
}

#[expect(
    clippy::format_push_string,
    reason = "Presentation metadata is bounded by the slide count."
)]
pub(crate) fn presentation(slide_count: usize) -> String {
    let mut slides = String::new();
    for number in 0..slide_count {
        slides.push_str(&format!(
            "<p:sldId id=\"{}\" r:id=\"rId{}\"/>",
            256 + number,
            number + 2
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:presentation xmlns:a=\"{DRAWING_NS}\" xmlns:r=\"{REL_NS}\" xmlns:p=\"{PRESENTATION_NS}\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{slides}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\" type=\"screen16x9\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
    )
}

pub(crate) fn presentation_relationships(slide_count: usize) -> String {
    let mut entries = vec![("rId1", slide_master_type(), "slideMasters/slideMaster1.xml")];
    for number in 1..=slide_count {
        entries.push((
            Box::leak(format!("rId{}", number + 1).into_boxed_str()),
            slide_type(),
            Box::leak(format!("slides/slide{number}.xml").into_boxed_str()),
        ));
    }
    entries.extend([
        ("rIdTheme", theme_type(), "theme/theme1.xml"),
        ("rIdPresProps", pres_props_type(), "presProps.xml"),
        ("rIdViewProps", view_props_type(), "viewProps.xml"),
        ("rIdTableStyles", table_styles_type(), "tableStyles.xml"),
    ]);
    relationships(&entries)
}

pub(crate) fn master() -> String {
    let shapes = placeholder_shape(PlaceholderSpec {
        id: "2",
        name: "Title 1",
        kind: "title",
        index: 0,
        x: 457_200,
        y: 274_638,
        cx: 11_277_600,
        cy: 1_000_000,
        autofit: false,
        style: "",
    }) + &placeholder_shape(PlaceholderSpec {
        id: "3",
        name: "Body 1",
        kind: "body",
        index: 1,
        x: 457_200,
        y: 1_500_000,
        cx: 11_277_600,
        cy: 5_000_000,
        autofit: true,
        style: "",
    });
    let group = group_shape();
    let styles = master_text_styles();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldMaster xmlns:a=\"{DRAWING_NS}\" xmlns:r=\"{REL_NS}\" xmlns:p=\"{PRESENTATION_NS}\"><p:cSld name=\"Tether master\"><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{group}<p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"1\" r:id=\"rId1\"/><p:sldLayoutId id=\"2\" r:id=\"rId2\"/></p:sldLayoutIdLst>{styles}</p:sldMaster>"
    )
}

pub(crate) fn layout_title() -> String {
    let shapes = format!(
        "{}{}",
        placeholder_shape(PlaceholderSpec {
            id: "2",
            name: "Title 1",
            kind: "title",
            index: 0,
            x: 914_400,
            y: 1_400_000,
            cx: 10_363_200,
            cy: 1_500_000,
            autofit: false,
            style: title_layout_style(),
        },),
        placeholder_shape(PlaceholderSpec {
            id: "3",
            name: "Subtitle 1",
            kind: "subTitle",
            index: 1,
            x: 1_371_600,
            y: 3_300_000,
            cx: 9_448_800,
            cy: 1_200_000,
            autofit: false,
            style: subtitle_layout_style(),
        },)
    );
    layout("Title Slide", "title", &shapes)
}

pub(crate) fn layout_title_content() -> String {
    let shapes = format!(
        "{}{}",
        placeholder_shape(PlaceholderSpec {
            id: "2",
            name: "Title 1",
            kind: "title",
            index: 0,
            x: 457_200,
            y: 274_638,
            cx: 11_277_600,
            cy: 1_000_000,
            autofit: false,
            style: "",
        },),
        placeholder_shape(PlaceholderSpec {
            id: "3",
            name: "Content Placeholder 2",
            kind: "body",
            index: 1,
            x: 457_200,
            y: 1_500_000,
            cx: 11_277_600,
            cy: 5_000_000,
            autofit: true,
            style: "",
        },)
    );
    layout("Title and Content", "obj", &shapes)
}

fn layout(name: &str, kind: &str, shapes: &str) -> String {
    let group = group_shape();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldLayout xmlns:a=\"{DRAWING_NS}\" xmlns:r=\"{REL_NS}\" xmlns:p=\"{PRESENTATION_NS}\" matchingName=\"{name}\" type=\"{kind}\" preserve=\"1\"><p:cSld name=\"{name}\"><p:spTree>{group}<p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
    )
}

#[derive(Clone, Copy)]
struct PlaceholderSpec<'a> {
    id: &'a str,
    name: &'a str,
    kind: &'a str,
    index: u8,
    x: u32,
    y: u32,
    cx: u32,
    cy: u32,
    autofit: bool,
    style: &'a str,
}

fn placeholder_shape(spec: PlaceholderSpec<'_>) -> String {
    let body = if spec.autofit {
        "<a:bodyPr wrap=\"square\"><a:normAutofit/></a:bodyPr>"
    } else {
        "<a:bodyPr/>"
    };
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"{}\" idx=\"{}\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody>{body}{}<a:p/></p:txBody></p:sp>",
        spec.id, spec.name, spec.kind, spec.index, spec.x, spec.y, spec.cx, spec.cy, spec.style
    )
}

fn group_shape() -> &'static str {
    "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"
}

pub(crate) fn master_relationships() -> String {
    relationships(&[
        (
            "rId1",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout",
            "../slideLayouts/slideLayout1.xml",
        ),
        (
            "rId2",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout",
            "../slideLayouts/slideLayout2.xml",
        ),
        ("rId3", theme_type(), "../theme/theme1.xml"),
    ])
}

pub(crate) fn layout_relationships() -> String {
    relationships(&[(
        "rId1",
        slide_master_type(),
        "../slideMasters/slideMaster1.xml",
    )])
}

pub(crate) fn presentation_properties() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:presentationPr xmlns:a=\"{DRAWING_NS}\" xmlns:p=\"{PRESENTATION_NS}\"><p:showPr><p:present/></p:showPr></p:presentationPr>"
    )
}

pub(crate) fn view_properties() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:viewPr xmlns:a=\"{DRAWING_NS}\" xmlns:p=\"{PRESENTATION_NS}\" lastView=\"slideView\"><p:normalViewPr><p:restoredLeft sz=\"15620\" autoAdjust=\"1\"/><p:restoredTop sz=\"94660\" autoAdjust=\"1\"/></p:normalViewPr><p:slideViewPr><p:cSldViewPr><p:cViewPr><p:scale><a:sx n=\"100000\" d=\"100000\"/><a:sy n=\"100000\" d=\"100000\"/></p:scale><p:origin x=\"0\" y=\"0\"/></p:cViewPr></p:cSldViewPr></p:slideViewPr><p:guideLst/></p:viewPr>"
    )
}

pub(crate) fn table_styles() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:tblStyleLst xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" def=\"{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}\"/>".into()
}

pub(crate) fn core_properties(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
        xml_text(title)
    )
}

pub(crate) fn app_properties() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\"><Application>Tether</Application></Properties>".into()
}

#[expect(
    clippy::format_push_string,
    reason = "Relationship XML is bounded by the fixed package graph."
)]
fn relationships(entries: &[(&str, &str, &str)]) -> String {
    let mut output = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (id, kind, target) in entries {
        output.push_str(&format!(
            "<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{target}\"/>",
        ));
    }
    output.push_str("</Relationships>");
    output
}

fn slide_master_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster"
}

fn slide_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
}

fn theme_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme"
}

fn pres_props_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps"
}

fn view_props_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps"
}

fn table_styles_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles"
}
