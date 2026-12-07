package app.tether.search.sources

import app.tether.R
import app.tether.core.generated.ProviderView
import app.tether.nav.providerDetailPath
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.search.matchesQuery
import app.tether.settings.CatalogModel
import app.tether.settings.ModelCatalogGateway
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Finds model providers by display name, and the models saved for each provider by id or display
 * name. Providers come first, then models. Only the saved model lists are read, so no network
 * call is made. A tap opens the provider's detail screen.
 *
 * [providerName] gives the display name of a provider, and [lookup] gives the "Provider" label.
 */
class ModelSearchSource(
    private val models: ModelCatalogGateway,
    private val lookup: StringLookup,
    private val providerName: (ProviderView) -> String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Settings

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val saved =
            withContext(Dispatchers.IO) {
                ProviderView.entries.flatMap { models.models(it) }
            }
        val providerLabel = lookup.text(R.string.search_extras_label_provider)
        val providerRows =
            ProviderView.entries
                .filter { matchesQuery(request.query, providerName(it)) }
                .map { providerResult(it, providerLabel) }
        val modelRows =
            saved
                .filter { matchesQuery(request.query, it.id, it.displayName) }
                .map { modelResult(it) }
        return (providerRows + modelRows)
            .distinctBy { it.key }
            .take(SearchSource.MAX_PER_SOURCE)
    }

    private fun providerResult(
        provider: ProviderView,
        label: String,
    ): SearchResult =
        SearchResult(
            key = "provider:${provider.name}",
            group = group,
            title = providerName(provider),
            target = SearchTarget.Screen(providerDetailPath(provider)),
            label = label,
        )

    private fun modelResult(model: CatalogModel): SearchResult =
        SearchResult(
            key = "model:${model.provider.name}:${model.id}",
            group = group,
            title = model.id,
            target = SearchTarget.Screen(providerDetailPath(model.provider)),
            label = providerName(model.provider),
        )
}
