package app.tether.review

import app.tether.core.generated.ProviderView
import app.tether.core.generated.ReviewFindingView
import app.tether.core.generated.ReviewModelView
import app.tether.core.generated.ReviewRuntime
import app.tether.core.generated.ReviewRuntimeException
import app.tether.core.generated.ReviewView

/** A review result saved in the session transcript. */
data class ReviewResult(
    val summary: String,
    val findings: List<ReviewFindingView>,
    val model: String,
    val truncated: Boolean,
)

/** The explicitly selected model for reviews, or null to use the session model. */
data class ReviewModelChoice(
    val provider: ProviderView,
    val modelId: String,
)

/** A review call failed with a user-facing category. */
sealed interface ReviewProblem {
    data object NoChanges : ReviewProblem

    data object NoModel : ReviewProblem

    data object Offline : ReviewProblem

    data class Provider(
        val detail: String,
    ) : ReviewProblem

    data object Unavailable : ReviewProblem
}

/** The app boundary for the second-model review action and its saved model. */
interface ReviewGateway {
    fun run(sessionId: String): ReviewResult

    fun reviewModel(): ReviewModelChoice?

    fun setReviewModel(
        provider: ProviderView,
        modelId: String,
    )
}

/** The real gateway over the generated review runtime. */
class CoreReviewGateway(
    private val runtime: Lazy<ReviewRuntime>,
) : ReviewGateway {
    override fun run(sessionId: String): ReviewResult =
        guard { runtime.value.runReview(sessionId) }.toResult()

    override fun reviewModel(): ReviewModelChoice? =
        guard { runtime.value.reviewModel() }?.toChoice()

    override fun setReviewModel(
        provider: ProviderView,
        modelId: String,
    ) = guard { runtime.value.setReviewModel(provider, modelId) }

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (error: ReviewRuntimeException) {
            throw ReviewCallException(error.toProblem(), error)
        }
}

class ReviewCallException(
    val problem: ReviewProblem,
    cause: Throwable? = null,
) : Exception(cause)

private fun ReviewView.toResult(): ReviewResult = ReviewResult(summary, findings, model, truncated)

private fun ReviewModelView.toChoice(): ReviewModelChoice = ReviewModelChoice(provider, modelId)

private fun ReviewRuntimeException.toProblem(): ReviewProblem =
    when (this) {
        is ReviewRuntimeException.NoChanges -> ReviewProblem.NoChanges
        is ReviewRuntimeException.ModelUnavailable -> ReviewProblem.NoModel
        is ReviewRuntimeException.Failed ->
            if (reason.isOfflineFailure()) ReviewProblem.Offline else ReviewProblem.Provider(reason)
        is ReviewRuntimeException.NotFound,
        is ReviewRuntimeException.Unavailable,
        -> ReviewProblem.Unavailable
    }

private fun String?.isOfflineFailure(): Boolean =
    this?.let { detail ->
        listOf("offline", "network", "timed out", "timeout").any(detail::containsIgnoreCase)
    } == true

private fun String.containsIgnoreCase(value: String): Boolean = contains(value, ignoreCase = true)
