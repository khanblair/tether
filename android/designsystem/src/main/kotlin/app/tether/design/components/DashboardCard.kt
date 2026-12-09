package app.tether.design.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace

/**
 * A home card: a surface with a hairline border and no shadow. An optional [title] heads the
 * card, with an [action] slot at its end. Children stack [TetherSpace.space3] apart.
 *
 * Set [rows] when the content is list rows. A row brings its own 16 dp side padding and its own
 * height, so the card adds neither: the title and the row text share one left edge, the rows run
 * to the card edge (a pressed row fills it), and nothing stacks a second gap on the row's own.
 */
@Composable
fun DashboardCard(
    modifier: Modifier = Modifier,
    title: String? = null,
    action: (@Composable () -> Unit)? = null,
    rows: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherRadius.md)
    val frame =
        if (rows) {
            Modifier.padding(vertical = TetherSpace.space1)
        } else {
            Modifier.padding(TetherSpace.space4)
        }
    val gap = if (rows) Arrangement.Top else Arrangement.spacedBy(TetherSpace.space3)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .clip(shape)
                .background(colors.surface)
                .border(TetherBorder.hairline, colors.line, shape)
                .then(frame),
        verticalArrangement = gap,
    ) {
        if (title != null) {
            // The action is a text button with its own inner padding, so the end gap is smaller.
            val header =
                if (rows) {
                    Modifier.padding(start = TetherSpace.space4, end = TetherSpace.space2)
                } else {
                    Modifier
                }
            Row(
                modifier = Modifier.fillMaxWidth().then(header),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.text,
                    modifier = Modifier.weight(1f).semantics { heading() },
                )
                action?.invoke()
            }
        }
        content()
    }
}
