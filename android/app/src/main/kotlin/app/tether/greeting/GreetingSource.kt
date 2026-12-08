package app.tether.greeting

import androidx.compose.runtime.staticCompositionLocalOf
import java.time.LocalDate
import kotlin.random.Random

/**
 * What the start screens need to pick a greeting: the profile name, and a seed that stays the same
 * while the app is open and changes when the date does. So a greeting holds still on a screen, and
 * a new day, or a new launch, gives another one. The line is never chosen by the time of day.
 */
class GreetingSource(
    private val profileName: () -> String,
    private val today: () -> LocalDate = { LocalDate.now() },
    private val newSeed: () -> Long = { Random.nextLong() },
) {
    private var day: LocalDate? = null
    private var seed = 0L

    /** The seed for today. It is drawn on the first call and again when the local date changes. */
    @Synchronized
    fun seed(): Long {
        val date = today()
        if (date != day) {
            day = date
            seed = newSeed()
        }
        return seed
    }

    /** The profile name as it is now, trimmed, or an empty text when none is set. */
    fun name(): String = profileName().trim()
}

/** The source the start screens read. The default has no name, so a bare screen still works. */
val LocalGreetingSource = staticCompositionLocalOf { GreetingSource(profileName = { "" }) }

/**
 * One greeting from [plain] and [named]. Without a name only [plain] lines are used. With one,
 * about half of the picks are a [named] line, with the name put where `%1$s` stands. The same
 * [seed] always gives the same line.
 */
internal fun pickGreeting(
    plain: List<String>,
    named: List<String>,
    name: String,
    seed: Long,
): String {
    val random = Random(seed)
    val useName = name.isNotBlank() && named.isNotEmpty() && random.nextBoolean()
    return if (useName) named.random(random).format(name) else plain.random(random)
}
