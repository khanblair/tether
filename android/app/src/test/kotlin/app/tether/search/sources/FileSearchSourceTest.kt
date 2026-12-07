package app.tether.search.sources

import app.tether.files.DirListing
import app.tether.files.FilePreview
import app.tether.files.FileTextHit
import app.tether.files.FilesGateway
import app.tether.home.FakeProjectGateway
import app.tether.home.ProjectInfo
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchTarget
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val RESULT_CAP = 30

class FileSearchSourceTest {
    private val blog = ProjectInfo("p1", "Blog", lastActivityMs = 2_000L)
    private val tools = ProjectInfo("p2", "Tools", lastActivityMs = 1_000L)

    @Test
    fun aNameMatchGivesTheFolderAsSnippetAndTheProjectAsLabel() =
        runTest {
            val files = StubFiles(names = mapOf("p1" to listOf("docs/Notes.md")))
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            val result = source.search(SearchRequest("notes")).single()

            assertEquals("file:p1:docs/Notes.md", result.key)
            assertEquals("Notes.md", result.title)
            assertEquals("docs", result.snippet)
            assertEquals("Blog", result.label)
            assertEquals(SearchTarget.File("p1", "docs/Notes.md", null), result.target)
            assertEquals(SearchGroup.Files, result.group)
        }

    @Test
    fun aTextMatchGivesTheLineAsSnippetAndItsNumberInTheTarget() =
        runTest {
            val line = FileTextHit("src/Parser.kt", 12, "    val parser = Parser()  ")
            val files = StubFiles(lines = mapOf("p1" to listOf(line)))
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            val result = source.search(SearchRequest("parser")).single()

            assertEquals("file:p1:src/Parser.kt", result.key)
            assertEquals("Parser.kt", result.title)
            assertEquals("val parser = Parser()", result.snippet)
            assertEquals(SearchTarget.File("p1", "src/Parser.kt", 12), result.target)
        }

    @Test
    fun aFileThatMatchesByNameAndText_isOneResultWithTheLine() =
        runTest {
            val line = FileTextHit("notes.md", 3, "Notes for the release")
            val files =
                StubFiles(
                    names = mapOf("p1" to listOf("notes.md")),
                    lines = mapOf("p1" to listOf(line)),
                )
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            val results = source.search(SearchRequest("notes"))

            assertEquals(1, results.size)
            assertEquals(SearchTarget.File("p1", "notes.md", 3), results.single().target)
            assertEquals("Notes for the release", results.single().snippet)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val files =
                StubFiles(
                    names = mapOf("p1" to listOf("docs/Other.md")),
                    lines = mapOf("p1" to listOf(FileTextHit("a.kt", 1, "nothing here"))),
                )
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            assertTrue(source.search(SearchRequest("notes")).isEmpty())
        }

    @Test
    fun matchingIgnoresLetterCase() =
        runTest {
            val files =
                StubFiles(
                    names = mapOf("p1" to listOf("docs/notes.md")),
                    lines = mapOf("p1" to listOf(FileTextHit("a.kt", 7, "TODO: Fix Parser"))),
                )
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            val results = source.search(SearchRequest("NOTES"))
            val todo = source.search(SearchRequest("todo parser")).single()

            assertEquals(listOf("file:p1:docs/notes.md"), results.map { it.key })
            assertEquals(SearchTarget.File("p1", "a.kt", 7), todo.target)
        }

    @Test
    fun nameMatchesComeBeforeTextMatches() =
        runTest {
            val files =
                StubFiles(
                    names = mapOf("p1" to listOf("zeta/notes.md")),
                    lines = mapOf("p1" to listOf(FileTextHit("alpha.md", 1, "a note here"))),
                )
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog)))

            val keys = source.search(SearchRequest("note")).map { it.key }

            assertEquals(listOf("file:p1:zeta/notes.md", "file:p1:alpha.md"), keys)
        }

    @Test
    fun aProjectInTheRequestSearchesOnlyThatProject() =
        runTest {
            val files =
                StubFiles(
                    names =
                        mapOf(
                            "p1" to listOf("a/hit.md"),
                            "p2" to listOf("b/hit.md"),
                        ),
                )
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog, tools)))

            val results = source.search(SearchRequest("hit", projectId = "p2"))

            assertEquals(listOf("file:p2:b/hit.md"), results.map { it.key })
            assertEquals("Tools", results.single().label)
        }

    @Test
    fun resultsAreCappedAt30() =
        runTest {
            val projects = (1..8).map { ProjectInfo("p$it", "Project $it", it.toLong()) }
            val names =
                projects.associate { project ->
                    project.id to (1..5).map { "dir/note$it.md" }
                }
            val source = FileSearchSource(StubFiles(names = names), FakeProjectGateway(projects))

            val results = source.search(SearchRequest("note"))

            assertEquals(RESULT_CAP, results.size)
        }

    @Test
    fun onlyTheTwentyMostRecentlyUsedProjectsAreSearched() =
        runTest {
            val projects = (0..21).map { ProjectInfo("p$it", "Project $it", it.toLong()) }
            val names = projects.associate { it.id to listOf("note.md") }
            val source = FileSearchSource(StubFiles(names = names), FakeProjectGateway(projects))

            val keys = source.search(SearchRequest("note")).map { it.key }

            assertEquals(20, keys.size)
            assertTrue("file:p0:note.md" !in keys)
            assertTrue("file:p1:note.md" !in keys)
            assertTrue("file:p21:note.md" in keys)
        }

    @Test
    fun aProjectWhoseCallsThrowIsSkipped() =
        runTest {
            val files =
                StubFiles(names = mapOf("p2" to listOf("tools/hit.md")), failing = setOf("p1"))
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog, tools)))

            val keys = source.search(SearchRequest("hit")).map { it.key }

            assertEquals(listOf("file:p2:tools/hit.md"), keys)
        }

    @Test
    fun theSearchThrowsWhenEveryProjectFails() =
        runTest {
            val files = StubFiles(failing = setOf("p1", "p2"))
            val source = FileSearchSource(files, FakeProjectGateway(listOf(blog, tools)))

            val failure = runCatching { source.search(SearchRequest("hit")) }.exceptionOrNull()

            assertTrue(failure is IllegalStateException)
        }

    @Test
    fun noProjectsGivesNoResultsAndNoFailure() =
        runTest {
            val source = FileSearchSource(StubFiles(), FakeProjectGateway(emptyList()))

            assertTrue(source.search(SearchRequest("hit")).isEmpty())
        }
}

/** A files gateway whose answers are set per project id. A project in [failing] throws. */
private class StubFiles(
    private val names: Map<String, List<String>> = emptyMap(),
    private val lines: Map<String, List<FileTextHit>> = emptyMap(),
    private val failing: Set<String> = emptySet(),
) : FilesGateway {
    override fun projectName(projectId: String): String? = null

    override fun listDir(
        projectId: String,
        dir: String,
        showIgnored: Boolean,
    ): DirListing = unused()

    override fun readFile(
        projectId: String,
        path: String,
    ): FilePreview = unused()

    override fun searchFileNames(
        projectId: String,
        pattern: String,
        limit: Int,
    ): List<String> {
        if (projectId in failing) error("names failed")
        return names[projectId].orEmpty()
    }

    override fun searchFileText(
        projectId: String,
        text: String,
        limit: Int,
    ): List<FileTextHit> {
        if (projectId in failing) error("text failed")
        return lines[projectId].orEmpty()
    }

    private fun unused(): Nothing = error("not used by this test")
}
