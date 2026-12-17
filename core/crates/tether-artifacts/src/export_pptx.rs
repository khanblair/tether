use std::io::Cursor;

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::error::ArtifactError;
use crate::ooxml::zip_file;
use crate::pptx_parts::{
    app_properties, content_types, core_properties, layout_relationships, layout_title,
    layout_title_content, master, master_relationships, presentation, presentation_properties,
    presentation_relationships, root_relationships, table_styles, view_properties,
};
use crate::pptx_slide::render_slides;
use crate::pptx_theme::theme;

pub(crate) fn pptx(title: &str, text: &str) -> Result<Vec<u8>, ArtifactError> {
    let slides = render_slides(text)?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip_file(
        &mut zip,
        options,
        "[Content_Types].xml",
        &content_types(slides.len()),
    )?;
    zip_file(&mut zip, options, "_rels/.rels", &root_relationships())?;
    zip_file(
        &mut zip,
        options,
        "docProps/core.xml",
        &core_properties(title),
    )?;
    zip_file(&mut zip, options, "docProps/app.xml", &app_properties())?;
    write_presentation_parts(&mut zip, options, slides.len())?;
    for (index, slide) in slides.iter().enumerate() {
        let number = index + 1;
        zip_file(
            &mut zip,
            options,
            &format!("ppt/slides/slide{number}.xml"),
            &slide.xml,
        )?;
        zip_file(
            &mut zip,
            options,
            &format!("ppt/slides/_rels/slide{number}.xml.rels"),
            &slide.relationships,
        )?;
    }
    Ok(zip
        .finish()
        .map_err(|error| ArtifactError::Invalid(error.to_string()))?
        .into_inner())
}

fn write_presentation_parts(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
    slide_count: usize,
) -> Result<(), ArtifactError> {
    zip_file(
        zip,
        options,
        "ppt/presentation.xml",
        &presentation(slide_count),
    )?;
    zip_file(
        zip,
        options,
        "ppt/_rels/presentation.xml.rels",
        &presentation_relationships(slide_count),
    )?;
    zip_file(
        zip,
        options,
        "ppt/presProps.xml",
        &presentation_properties(),
    )?;
    zip_file(zip, options, "ppt/viewProps.xml", &view_properties())?;
    zip_file(zip, options, "ppt/tableStyles.xml", &table_styles())?;
    zip_file(zip, options, "ppt/theme/theme1.xml", &theme())?;
    zip_file(zip, options, "ppt/slideMasters/slideMaster1.xml", &master())?;
    zip_file(
        zip,
        options,
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        &master_relationships(),
    )?;
    let title_layout = layout_title();
    let content_layout = layout_title_content();
    let relationships = layout_relationships();
    write_layout(zip, options, 1, &title_layout, &relationships)?;
    write_layout(zip, options, 2, &content_layout, &relationships)
}

fn write_layout(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
    number: u8,
    layout: &str,
    relationships: &str,
) -> Result<(), ArtifactError> {
    zip_file(
        zip,
        options,
        &format!("ppt/slideLayouts/slideLayout{number}.xml"),
        layout,
    )?;
    zip_file(
        zip,
        options,
        &format!("ppt/slideLayouts/_rels/slideLayout{number}.xml.rels"),
        relationships,
    )
}
