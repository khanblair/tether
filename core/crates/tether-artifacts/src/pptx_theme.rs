const DRAWING_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(crate) fn theme() -> String {
    let colors = color_scheme();
    let fonts = font_scheme();
    let formats = format_scheme();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><a:theme xmlns:a=\"{DRAWING_NS}\" name=\"Tether Neutral\"><a:themeElements>{colors}{fonts}{formats}</a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"
    )
}

pub(crate) fn master_text_styles() -> String {
    format!(
        "<p:txStyles>{}{}{}</p:txStyles>",
        title_style(),
        body_style(),
        other_style()
    )
}

fn title_style() -> &'static str {
    "<p:titleStyle><a:lvl1pPr algn=\"l\"><a:defRPr sz=\"3600\" b=\"1\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle>"
}

fn body_style() -> String {
    let levels = [
        (1, "342900", "-342900", "2400"),
        (2, "742950", "-285750", "2000"),
        (3, "1143000", "-228600", "1800"),
        (4, "1600200", "-228600", "1800"),
        (5, "2057400", "-228600", "1800"),
    ];
    let levels = levels
        .into_iter()
        .map(|(level, margin, indent, size)| body_level(level, margin, indent, size))
        .collect::<String>();
    format!("<p:bodyStyle>{levels}</p:bodyStyle>")
}

fn body_level(level: u8, margin: &str, indent: &str, size: &str) -> String {
    format!(
        "<a:lvl{level}pPr marL=\"{margin}\" indent=\"{indent}\" algn=\"l\"><a:buFont typeface=\"Arial\"/><a:buChar char=\"&#8226;\"/><a:defRPr sz=\"{size}\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl{level}pPr>"
    )
}

fn other_style() -> &'static str {
    "<p:otherStyle><a:defPPr/><a:lvl1pPr><a:defRPr sz=\"1800\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill></a:defRPr></a:lvl1pPr></p:otherStyle>"
}

pub(crate) fn title_layout_style() -> &'static str {
    "<a:lstStyle><a:lvl1pPr algn=\"ctr\"><a:buNone/><a:defRPr sz=\"4400\"/></a:lvl1pPr></a:lstStyle>"
}

pub(crate) fn subtitle_layout_style() -> &'static str {
    "<a:lstStyle><a:lvl1pPr algn=\"ctr\"><a:buNone/><a:defRPr sz=\"2400\"><a:solidFill><a:schemeClr val=\"tx1\"><a:lumMod val=\"65000\"/><a:lumOff val=\"35000\"/></a:schemeClr></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>"
}

fn color_scheme() -> &'static str {
    "<a:clrScheme name=\"Tether Neutral\"><a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1><a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1><a:dk2><a:srgbClr val=\"404040\"/></a:dk2><a:lt2><a:srgbClr val=\"FFFFFF\"/></a:lt2><a:accent1><a:srgbClr val=\"666666\"/></a:accent1><a:accent2><a:srgbClr val=\"808080\"/></a:accent2><a:accent3><a:srgbClr val=\"999999\"/></a:accent3><a:accent4><a:srgbClr val=\"B3B3B3\"/></a:accent4><a:accent5><a:srgbClr val=\"CCCCCC\"/></a:accent5><a:accent6><a:srgbClr val=\"E6E6E6\"/></a:accent6><a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink><a:folHlink><a:srgbClr val=\"954F72\"/></a:folHlink></a:clrScheme>"
}

fn font_scheme() -> &'static str {
    "<a:fontScheme name=\"Tether Fonts\"><a:majorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme>"
}

fn format_scheme() -> String {
    let fills = fill_styles();
    let lines = line_styles();
    let effects = effect_styles();
    let backgrounds = background_styles();
    format!(
        "<a:fmtScheme name=\"Tether Format\"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{backgrounds}</a:bgFillStyleLst></a:fmtScheme>"
    )
}

fn fill_styles() -> &'static str {
    "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:gradFill rotWithShape=\"1\"><a:gsLst><a:gs pos=\"0\"><a:schemeClr val=\"phClr\"/></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"phClr\"/></a:gs></a:gsLst><a:lin ang=\"5400000\" scaled=\"0\"/></a:gradFill><a:gradFill rotWithShape=\"1\"><a:gsLst><a:gs pos=\"0\"><a:schemeClr val=\"phClr\"/></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"phClr\"/></a:gs></a:gsLst><a:path path=\"circle\"><a:fillToRect l=\"50000\" t=\"50000\" r=\"50000\" b=\"50000\"/></a:path></a:gradFill>"
}

fn line_styles() -> &'static str {
    "<a:ln w=\"9525\" cap=\"flat\" cmpd=\"sng\" algn=\"ctr\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:prstDash val=\"solid\"/><a:round/><a:headEnd len=\"sm\" type=\"none\" w=\"sm\"/><a:tailEnd len=\"sm\" type=\"none\" w=\"sm\"/></a:ln><a:ln w=\"25400\" cap=\"flat\" cmpd=\"sng\" algn=\"ctr\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:prstDash val=\"solid\"/><a:round/><a:headEnd len=\"sm\" type=\"none\" w=\"sm\"/><a:tailEnd len=\"sm\" type=\"none\" w=\"sm\"/></a:ln><a:ln w=\"38100\" cap=\"flat\" cmpd=\"sng\" algn=\"ctr\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:prstDash val=\"solid\"/><a:round/><a:headEnd len=\"sm\" type=\"none\" w=\"sm\"/><a:tailEnd len=\"sm\" type=\"none\" w=\"sm\"/></a:ln>"
}

fn effect_styles() -> &'static str {
    "<a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle>"
}

fn background_styles() -> &'static str {
    "<a:solidFill><a:schemeClr val=\"lt1\"/></a:solidFill><a:gradFill rotWithShape=\"1\"><a:gsLst><a:gs pos=\"0\"><a:schemeClr val=\"lt1\"/></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"lt1\"/></a:gs></a:gsLst><a:lin ang=\"5400000\" scaled=\"0\"/></a:gradFill><a:gradFill rotWithShape=\"1\"><a:gsLst><a:gs pos=\"0\"><a:schemeClr val=\"lt1\"/></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"lt1\"/></a:gs></a:gsLst><a:path path=\"circle\"><a:fillToRect l=\"50000\" t=\"50000\" r=\"50000\" b=\"50000\"/></a:path></a:gradFill>"
}
