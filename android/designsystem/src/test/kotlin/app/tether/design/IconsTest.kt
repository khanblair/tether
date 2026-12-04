package app.tether.design

import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class IconsTest {
    private val icons: List<ImageVector> =
        listOf(
            TetherIcons.CircleCheck,
            TetherIcons.CircleX,
            TetherIcons.CircleDot,
            TetherIcons.ChevronRight,
            TetherIcons.ArrowLeft,
            TetherIcons.FileText,
            TetherIcons.ChevronLeft,
            TetherIcons.Zap,
            TetherIcons.Trash2,
            TetherIcons.Eye,
            TetherIcons.EyeOff,
            TetherIcons.KeyRound,
            TetherIcons.Menu,
            TetherIcons.Search,
            TetherIcons.Bell,
            TetherIcons.Settings,
            TetherIcons.Folder,
            TetherIcons.FolderOpen,
            TetherIcons.GitBranch,
            TetherIcons.Package,
            TetherIcons.Plus,
            TetherIcons.Brain,
            TetherIcons.Loader,
            TetherIcons.CirclePause,
            TetherIcons.X,
            TetherIcons.House,
            TetherIcons.Sun,
            TetherIcons.Moon,
            TetherIcons.Monitor,
            TetherIcons.ChartColumn,
            TetherIcons.Activity,
            TetherIcons.ChevronDown,
            TetherIcons.Pin,
            TetherIcons.PinOff,
            TetherIcons.SquarePen,
            TetherIcons.ListFilter,
            TetherIcons.Check,
        )

    @Test
    fun everyIconUsesTheTwentyFourDpGrid() {
        icons.forEach { icon ->
            assertEquals(icon.name, 24.dp, icon.defaultWidth)
            assertEquals(icon.name, 24.dp, icon.defaultHeight)
            assertEquals(icon.name, 24f, icon.viewportWidth, 0f)
            assertEquals(icon.name, 24f, icon.viewportHeight, 0f)
        }
    }

    @Test
    fun everyIconHasDrawnContent() {
        icons.forEach { icon ->
            assertTrue(icon.name, icon.root.size > 0)
        }
    }
}
