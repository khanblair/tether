package app.tether.memory

import app.tether.R
import app.tether.core.generated.VaultRuntimeException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AreaProblemMappingTest {
    @Test
    fun an_append_only_refusal_maps_to_the_append_only_problem() {
        assertEquals(AreaProblem.AppendOnly, VaultRuntimeException.AppendOnly().problem())
    }

    @Test
    fun an_unsafe_vault_note_maps_to_the_unsafe_content_problem() {
        assertEquals(AreaProblem.UnsafeContent, VaultRuntimeException.UnsafeContent().problem())
    }

    @Test
    fun the_append_only_problem_has_its_own_message() {
        assertEquals(R.string.vault_problem_append_only, AreaProblem.AppendOnly.messageRes())
    }

    @Test
    fun every_problem_has_a_message() {
        assertTrue(AreaProblem.entries.all { it.messageRes() != 0 })
    }
}
