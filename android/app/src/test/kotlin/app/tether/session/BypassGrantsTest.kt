package app.tether.session

import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class BypassGrantsTest {
    @Before
    fun setUp() = BypassGrants.clearForTests()

    @After
    fun tearDown() = BypassGrants.clearForTests()

    @Test
    fun a_session_is_not_unlocked_until_the_person_unlocks_it() {
        assertFalse(BypassGrants.isGranted("s1"))
    }

    @Test
    fun an_unlock_covers_only_its_own_session() {
        BypassGrants.grant("s1")
        assertTrue(BypassGrants.isGranted("s1"))
        assertFalse(BypassGrants.isGranted("s2"))
    }

    @Test
    fun a_revoked_unlock_is_gone() {
        BypassGrants.grant("s1")
        BypassGrants.revoke("s1")
        assertFalse(BypassGrants.isGranted("s1"))
    }
}
