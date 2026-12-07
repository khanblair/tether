package app.tether.artifacts

private const val SHEET_NAME_LIMIT = 31
private const val DEFAULT_SHEET_NAME = "Sheet 1"
private const val PROPOSAL_TEXT_LIMIT = 100
private const val PROPOSAL_TEXT_COLOR = "#202020"
private const val TEXT_ELEMENT_X = 48f
private const val TEXT_ELEMENT_Y = 48f
private const val TEXT_ELEMENT_WIDTH = 704f
private const val TEXT_ELEMENT_HEIGHT = 48f

/** Converts a session reply into a reviewable local artifact draft. */
fun sessionArtifactProposal(
    kind: ArtifactKind,
    title: String,
    text: String,
): ArtifactContent {
    val trimmed = text.trim()
    val structured = runCatching { ArtifactContent.fromJson(trimmed) }.getOrNull()
    if (structured?.kind == kind) return structured
    val lines = trimmed.lines().filter(String::isNotBlank)
    return when (kind) {
        ArtifactKind.Docs, ArtifactKind.Text -> DocContent(listOf(DocBlock("paragraph", trimmed)))
        ArtifactKind.Slides -> SlideContent(listOf(SlideData(title, lines, "")))
        ArtifactKind.Sheets -> sheetDraft(title, lines)
        ArtifactKind.Design -> designDraft(trimmed)
        ArtifactKind.Data -> dataDraft(lines)
    }
}

private fun sheetDraft(
    title: String,
    lines: List<String>,
): SheetContent =
    SheetContent(
        listOf(
            SheetData(
                title.take(SHEET_NAME_LIMIT).ifBlank { DEFAULT_SHEET_NAME },
                lines.map { it.split(',').map(String::trim) },
            ),
        ),
    )

private fun designDraft(trimmed: String): DesignContent =
    DesignContent(
        DEFAULT_DESIGN_WIDTH,
        DEFAULT_DESIGN_HEIGHT,
        listOf(
            DesignElementData(
                kind = "text",
                x = TEXT_ELEMENT_X,
                y = TEXT_ELEMENT_Y,
                width = TEXT_ELEMENT_WIDTH,
                height = TEXT_ELEMENT_HEIGHT,
                text = trimmed.take(PROPOSAL_TEXT_LIMIT),
                fill = PROPOSAL_TEXT_COLOR,
            ),
        ),
    )

private fun dataDraft(lines: List<String>): DataContent {
    val rows =
        lines.map { line ->
            line.split(',').map { DataValue(DataType.Text, it.trim()) }
        }
    val width = rows.maxOfOrNull(List<DataValue>::size)?.coerceAtLeast(1) ?: 1
    return DataContent(
        (1..width).map { "Column $it" },
        rows.map { row ->
            row +
                List(width - row.size) { DataValue(DataType.Null, "") }
        },
        null,
    )
}
