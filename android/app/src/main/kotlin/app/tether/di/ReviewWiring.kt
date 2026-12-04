package app.tether.di

import app.tether.core.generated.ReviewRuntime
import app.tether.review.CoreReviewGateway
import app.tether.review.ReviewGateway

/** Creates the review gateway without growing the central app module. */
internal fun createReviewGateway(module: AppModule): ReviewGateway =
    CoreReviewGateway(
        lazy { ReviewRuntime(module.databasePath, module.workspacesRoot, module.vault) },
    )
