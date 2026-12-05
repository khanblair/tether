package app.tether.design.screenshots

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTopBar
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.ParameterizedRobolectricTestRunner.Parameters
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** One way to render a component: the theme and the font scale. */
enum class Variant(
    val slug: String,
    val mode: ThemeMode,
    val fontScale: Float,
) {
    Light("light", ThemeMode.Light, 1f),
    Dark("dark", ThemeMode.Dark, 1f),
    Font200("font200", ThemeMode.Light, 2f),
}

/**
 * Reference images for the P0 components in light, dark, and 200 percent font scale (P1-19).
 * `just screenshots-record` rewrites the images in `src/test/screenshots`. CI compares against
 * them with `verifyRoborazziDebug`.
 */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w360dp-h640dp-xxhdpi")
class ComponentScreenshotTest(
    private val variant: Variant,
) {
    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun primaryButton() {
        capture("primary_button") {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                PrimaryButton(label = "Send", onClick = {}, modifier = Modifier.fillMaxWidth())
                PrimaryButton(
                    label = "Sending",
                    onClick = {},
                    modifier = Modifier.fillMaxWidth(),
                    loading = true,
                )
                PrimaryButton(
                    label = "Send",
                    onClick = {},
                    modifier = Modifier.fillMaxWidth(),
                    enabled = false,
                )
            }
        }
    }

    @Test
    fun topBar() {
        capture("top_bar") {
            Column {
                TetherTopBar(title = "Sessions")
                TetherTopBar(title = "Fix the login test", subtitle = "tether, running 2 min")
            }
        }
    }

    @Test
    fun theme() {
        capture("theme") { ThemeSwatch() }
    }

    private fun capture(
        name: String,
        content: @Composable () -> Unit,
    ) {
        // A frozen clock keeps the loading spinner on its first frame, so the image never flickers.
        composeRule.mainClock.autoAdvance = false
        composeRule.setContent {
            val density = LocalDensity.current
            CompositionLocalProvider(
                LocalDensity provides Density(density.density, variant.fontScale),
            ) {
                TetherTheme(mode = variant.mode) {
                    Surface(color = MaterialTheme.colorScheme.background) { content() }
                }
            }
        }
        composeRule.mainClock.advanceTimeByFrame()
        composeRule.onRoot().captureRoboImage("src/test/screenshots/${name}_${variant.slug}.png")
    }

    companion object {
        @JvmStatic
        @Parameters(name = "{0}")
        fun variants(): List<Array<Any>> = Variant.entries.map { arrayOf(it) }
    }
}

/** The color roles and the text styles of the theme, one row each. */
@Composable
private fun ThemeSwatch() {
    val colors = MaterialTheme.colorScheme
    val roles =
        listOf(
            "primary" to colors.primary,
            "onPrimary" to colors.onPrimary,
            "surface" to colors.surface,
            "onSurface" to colors.onSurface,
            "outline" to colors.outline,
            "error" to colors.error,
        )
    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        roles.forEach { (name, color) -> SwatchRow(name, color) }
        Text("Title style", style = MaterialTheme.typography.titleLarge)
        Text("Body style for a message", style = MaterialTheme.typography.bodyLarge)
        Text("val mono = 1", style = MaterialTheme.typography.labelLarge)
    }
}

@Composable
private fun SwatchRow(
    name: String,
    color: Color,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(modifier = Modifier.size(32.dp).background(color))
        Text(name, style = MaterialTheme.typography.bodyMedium)
    }
}
