// Lucide icons for list screens: pin, filter, compose, and check (ISC license, https://lucide.dev).
// Kept apart from TetherIcons.kt, which is at the 400-line limit.
// Numeric coordinates are icon geometry, so MagicNumber is suppressed for this file.
@file:Suppress("MagicNumber")

package app.tether.design

import androidx.compose.ui.graphics.vector.ImageVector

/** A pin, for Pin and for the Pinned group. */
val TetherIcons.Pin: ImageVector by lazy {
    tetherIcon("Pin") {
        strokeSvg("M12 17v5")
        strokeSvg(
            "M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12" +
                "a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7" +
                "a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
        )
    }
}

/** A crossed-out pin, for Unpin. */
val TetherIcons.PinOff: ImageVector by lazy {
    tetherIcon("PinOff") {
        strokeSvg("M12 17v5")
        strokeSvg("M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89")
        strokeSvg("m2 2 20 20")
        strokeSvg(
            "M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11",
        )
    }
}

/** A square with a pen, for New session. */
val TetherIcons.SquarePen: ImageVector by lazy {
    tetherIcon("SquarePen") {
        strokeSvg("M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7")
        strokeSvg(
            "M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1" +
                "-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z",
        )
    }
}

/** Three shortening lines, for Filter. */
val TetherIcons.ListFilter: ImageVector by lazy {
    tetherIcon("ListFilter") {
        strokeSvg("M3 6h18")
        strokeSvg("M7 12h10")
        strokeSvg("M10 18h4")
    }
}

/** A check mark, for a selected row. */
val TetherIcons.Check: ImageVector by lazy {
    tetherIcon("Check") {
        strokeSvg("M20 6 9 17l-5-5")
    }
}
