package app.tether.search.sources

import app.tether.R
import app.tether.core.generated.ProviderView
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.settings.CatalogModel
import app.tether.settings.ModelCatalogGateway
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val OVER_LIMIT = 35
private const val LABEL_PROVIDER = "Provider"

class ModelSearchSourceTest {
    private val lookup = StringLookup { id -> labels.getValue(id) }

    private fun source(catalog: ModelCatalogGateway) =
        ModelSearchSource(catalog, lookup) { provider -> provider.name }

    @Test
    fun providerNameMatchGivesAProviderResult() =
        runTest {
            val result =
                source(FakeCatalog()).search(SearchRequest("anthropic")).single()

            assertEquals("provider:ANTHROPIC", result.key)
            assertEquals(SearchGroup.Settings, result.group)
            assertEquals("ANTHROPIC", result.title)
            assertEquals(SearchTarget.Screen("providers/ANTHROPIC"), result.target)
            assertEquals(LABEL_PROVIDER, result.label)
            assertNull(result.snippet)
        }

    @Test
    fun modelIdMatchGivesAModelResultWithTheProviderAsLabel() =
        runTest {
            val catalog =
                FakeCatalog(
                    ProviderView.ANTHROPIC to listOf(model(ProviderView.ANTHROPIC, "claude-opus")),
                )

            val result = source(catalog).search(SearchRequest("opus")).single()

            assertEquals("model:ANTHROPIC:claude-opus", result.key)
            assertEquals("claude-opus", result.title)
            assertEquals(SearchTarget.Screen("providers/ANTHROPIC"), result.target)
            assertEquals("ANTHROPIC", result.label)
            assertNull(result.snippet)
        }

    @Test
    fun modelDisplayNameMatchFindsTheModel() =
        runTest {
            val catalog =
                FakeCatalog(
                    ProviderView.OPEN_AI to
                        listOf(model(ProviderView.OPEN_AI, "m-1", displayName = "Fast Mode")),
                )

            val results = source(catalog).search(SearchRequest("fast"))

            assertEquals(listOf("model:OPEN_AI:m-1"), results.map { it.key })
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val catalog =
                FakeCatalog(
                    ProviderView.ANTHROPIC to listOf(model(ProviderView.ANTHROPIC, "claude-opus")),
                )

            assertTrue(source(catalog).search(SearchRequest("battery")).isEmpty())
        }

    @Test
    fun matchIgnoresLetterCase() =
        runTest {
            val catalog =
                FakeCatalog(
                    ProviderView.ANTHROPIC to listOf(model(ProviderView.ANTHROPIC, "claude-opus")),
                )

            val results = source(catalog).search(SearchRequest("CLAUDE"))

            assertEquals(listOf("model:ANTHROPIC:claude-opus"), results.map { it.key })
        }

    @Test
    fun providersComeBeforeModels() =
        runTest {
            val catalog =
                FakeCatalog(
                    ProviderView.OPEN_AI to listOf(model(ProviderView.OPEN_AI, "open_ai-mini")),
                )

            val keys = source(catalog).search(SearchRequest("open_ai")).map { it.key }

            assertEquals(listOf("provider:OPEN_AI", "model:OPEN_AI:open_ai-mini"), keys)
        }

    @Test
    fun resultsAreLimitedToTheMaximum() =
        runTest {
            val many =
                (1..OVER_LIMIT).map { model(ProviderView.GEMINI, "model-$it") }

            val catalog = FakeCatalog(ProviderView.GEMINI to many)

            val results = source(catalog).search(SearchRequest("model"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test(expected = IllegalStateException::class)
    fun catalogFailureIsPassedOn() =
        runTest {
            source(FakeCatalog(failure = IllegalStateException("store down")))
                .search(SearchRequest("claude"))
        }

    private fun model(
        provider: ProviderView,
        id: String,
        displayName: String = id,
    ) = CatalogModel(provider, id, displayName)

    companion object {
        private val labels = mapOf(R.string.search_extras_label_provider to LABEL_PROVIDER)
    }
}

/** A catalog that returns the given saved models per provider, or throws [failure]. */
private class FakeCatalog(
    vararg lists: Pair<ProviderView, List<CatalogModel>>,
    private val failure: Exception? = null,
) : ModelCatalogGateway {
    private val byProvider = lists.toMap()

    override fun models(provider: ProviderView): List<CatalogModel> {
        failure?.let { throw it }
        return byProvider[provider].orEmpty()
    }
}
