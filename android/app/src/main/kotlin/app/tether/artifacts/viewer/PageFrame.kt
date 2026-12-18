package app.tether.artifacts.viewer

private const val FRAME_STYLE =
    "html,body{margin:0;height:100%;overflow:hidden}" +
        "iframe{position:fixed;top:0;left:0;width:100%;height:100%;border:0}"

/**
 * The policy of the outer page. The preview blocks network requests in the WebView, but that block
 * does not see a WebSocket or WebRTC. This policy stops them in the page itself: no connection of
 * any kind (`connect-src 'none'`), and the framed page may run its own inline script and style and
 * show `data:` images and fonts, nothing else. The frame inherits the policy of its parent.
 */
private const val FRAME_POLICY =
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; " +
        "img-src data:; font-src data:; connect-src 'none'; frame-src about:"

/**
 * Wraps [html] in a page that holds one frame filling the view. The preview WebView gives the top
 * page a height of 0 for `vh` units and percent heights, so a page that centers itself with them
 * ends up pinned to the top edge. A frame has its own full-size viewport, so the page lays out as
 * it would in a browser.
 */
internal fun framedPage(html: String): String =
    "<!DOCTYPE html><html><head><meta charset=\"utf-8\">" +
        "<meta http-equiv=\"Content-Security-Policy\" content=\"$FRAME_POLICY\">" +
        "<style>$FRAME_STYLE</style></head>" +
        "<body><iframe srcdoc=\"${escapeAttribute(html)}\"></iframe></body></html>"

private fun escapeAttribute(value: String): String =
    value.replace("&", "&amp;").replace("\"", "&quot;")
