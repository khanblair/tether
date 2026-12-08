package app.tether.session

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ComposerSuggestionTest {
    @Test fun aSuggestionPresentWhenTheComposerAppearedIsNotApplied() {
        assertFalse(isNewSuggestion(version = 0, applied = 0))
        assertFalse(isNewSuggestion(version = 3, applied = 3))
    }

    @Test fun aNewerVersionIsApplied() {
        assertTrue(isNewSuggestion(version = 1, applied = 0))
        assertTrue(isNewSuggestion(version = 4, applied = 3))
    }

    @Test fun aVersionTheComposerAlreadyTookIsNotAppliedAgain() {
        assertFalse(isNewSuggestion(version = 2, applied = 2))
        assertFalse(isNewSuggestion(version = 1, applied = 2))
    }
}
