// Lucide icons for the artifact viewer and its formats (ISC license, https://lucide.dev).
// Kept apart from TetherIcons.kt, which is at the 400-line limit.
// Numeric coordinates are icon geometry, so MagicNumber is suppressed for this file.
@file:Suppress("MagicNumber")

package app.tether.design

import androidx.compose.ui.graphics.vector.ImageVector

/** Two angle brackets, for a source or code view. */
val TetherIcons.Code: ImageVector by lazy {
    tetherIcon("Code") {
        strokeSvg("m16 18 6-6-6-6")
        strokeSvg("m8 6-6 6 6 6")
    }
}

/** A screen on a stand, for a slide deck. */
val TetherIcons.Presentation: ImageVector by lazy {
    tetherIcon("Presentation") {
        strokeSvg("M2 3h20")
        strokeSvg("M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3")
        strokeSvg("m7 21 5-5 5 5")
    }
}
