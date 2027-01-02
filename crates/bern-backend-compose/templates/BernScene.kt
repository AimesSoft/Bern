// Bern Compose runtime: page-level layout, fixed scenes, modals, forms,
// the search palette and the shapes of system controls. Generated build
// input; do not edit.
//
// Scenes keep one coordinate space and scale it as a whole, so pictures,
// text and touch targets stay registered. Modals are Material dialogs over
// the window; the search palette is one too. Controls keep their Material
// look; `shape: capsule` and `height` only size them.

@file:androidx.compose.ui.UiComposable

package dev.bern.runtime

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Search
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.AlignmentLine
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.HorizontalAlignmentLine
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.Measured
import androidx.compose.ui.layout.ParentDataModifier
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.offset
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// MARK: - Text styles

/// The weights and sizes `text { … }` in `style!` gives text styles, by
/// style name: a weight and a size in points, or null for Material's.
object BernTypography {
    var styles: Map<String, Pair<String, Double?>> = emptyMap()
}

private fun bernWeight(name: String): FontWeight = when (name) {
    "ultralight" -> FontWeight.W100
    "thin" -> FontWeight.W200
    "light" -> FontWeight.W300
    "medium" -> FontWeight.W500
    "semibold" -> FontWeight.W600
    "bold" -> FontWeight.W700
    "heavy" -> FontWeight.W800
    "black" -> FontWeight.W900
    else -> FontWeight.W400
}

/// The text shadow of what a `Marquee` carries, which runs over pictures.
val LocalBernTextShadow = staticCompositionLocalOf<Shadow?> { null }

/// The column or row a component is called in (its `ColumnScope` or
/// `RowScope`), so what the component lays out can take the free room
/// there, as it would written in place.
val LocalBernFlex = staticCompositionLocalOf<Any?> { null }

/// Takes the free room along the column (`column`) or row (`row`) it is
/// laid out in, as a scroll view does on the other targets.
@Composable
fun Modifier.bernFlexible(column: Boolean = true, row: Boolean = true, keeps: Boolean = false): Modifier =
    when (val scope = LocalBernFlex.current) {
        is ColumnScope -> if (column) with(scope) { this@bernFlexible.weight(1f) } else this
        is RowScope -> if (row) with(scope) {
            val weighted = this@bernFlexible.weight(1f)
            if (keeps && scope === BernRowScopeInstance) weighted.bernRowKeeps() else weighted
        } else this
        else -> this
    }

/// Forwards a container's `max_width` cap to an enclosing `BernRow` when a
/// component's flexible root runs inside one via `LocalBernFlex`.
@Composable
fun Modifier.bernFlexibleMaxWidth(max: Dp): Modifier =
    if (LocalBernFlex.current === BernRowScopeInstance) this.bernRowMaxWidth(max) else this

/// Material's type style for a Bern text style, with the weight and size
/// `style!` gives it, and a text's own `font_size` and `line_height` in
/// points. A size of its own takes the font's natural line height; a line
/// height splits its extra room above and below the line, as CSS does.
@Composable
fun bernTextStyle(
    style: String,
    size: Float? = null,
    lineHeight: Float? = null,
    fontFamily: String = "",
    textAlign: TextAlign = TextAlign.Unspecified,
): TextStyle {
    val typography = MaterialTheme.typography
    var text = when (style) {
        "large_title" -> typography.headlineLarge
        "title" -> typography.headlineSmall
        "title2" -> typography.titleLarge
        "title3" -> typography.titleMedium
        "headline" -> typography.titleSmall
        "subheadline" -> typography.bodyMedium
        "callout" -> typography.bodyMedium
        "footnote" -> typography.bodySmall
        "caption" -> typography.labelMedium
        "caption2" -> typography.labelSmall
        // `control`: a Material button's title.
        "control" -> typography.labelLarge
        "code" -> typography.bodyMedium.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace)
        else -> typography.bodyLarge
    }
    BernTypography.styles[style]?.let { (weight, points) ->
        text = text.copy(fontWeight = bernWeight(weight))
        if (points != null) text = text.copy(fontSize = points.sp, lineHeight = TextUnit.Unspecified, letterSpacing = 0.sp)
    }
    val localFamily = fontFamily.trim()
    val effectiveFamily = if (localFamily.isNotEmpty()) {
        localFamily
    } else if (style == "code") {
        ""
    } else {
        LocalBernFontFamily.current.trim()
    }
    if (effectiveFamily.isNotEmpty()) {
        val resolvedFont = remember(effectiveFamily, BernFontRegistry.version) {
            bernResolveFontFamily(effectiveFamily)
        }
        if (resolvedFont != null) {
            text = text.copy(fontFamily = resolvedFont)
        }
    }
    if (size != null) text = text.copy(fontSize = size.sp, lineHeight = TextUnit.Unspecified)
    if (lineHeight != null) {
        text = text.copy(
            lineHeight = lineHeight.sp,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
        )
    }
    LocalBernTextShadow.current?.let { text = text.copy(shadow = it) }
    if (textAlign != TextAlign.Unspecified) text = text.copy(textAlign = textAlign)
    return text
}

/// What `route` has lit of a text, as an outline: the text itself stays drawn
/// and a frame only moves the outline of its layer.
private class BernLitCut(
    private val layout: androidx.compose.ui.text.TextLayoutResult?, private val text: String, private val place: Double,
) : androidx.compose.ui.graphics.Shape {
    override fun createOutline(
        size: androidx.compose.ui.geometry.Size, layoutDirection: androidx.compose.ui.unit.LayoutDirection,
        density: androidx.compose.ui.unit.Density,
    ): androidx.compose.ui.graphics.Outline {
        val all = androidx.compose.ui.geometry.Rect(0f, 0f, size.width, size.height)
        val shown = layout ?: return androidx.compose.ui.graphics.Outline.Rectangle(all.copy(right = 0f))
        val whole = place.toInt()
        if (whole >= text.codePointCount(0, text.length)) return androidx.compose.ui.graphics.Outline.Rectangle(all)
        val at = text.offsetByCodePoints(0, whole)
        val box = shown.getBoundingBox(at)
        val line = shown.getLineForOffset(at)
        val end = box.left + box.width * (place - whole).toFloat()
        val top = shown.getLineTop(line)
        val cut = androidx.compose.ui.geometry.Rect(0f, top, end, shown.getLineBottom(line))
        if (line == 0) return androidx.compose.ui.graphics.Outline.Rectangle(cut)
        val path = androidx.compose.ui.graphics.Path()
        path.addRect(all.copy(bottom = top))
        path.addRect(cut)
        return androidx.compose.ui.graphics.Outline.Generic(path)
    }
}

/// A `Text` lit along `route`: faded, and over it the same text in a layer
/// whose outline moves every frame by itself. Nothing composes, lays out or
/// draws text again until the route or its clock changes.
@Composable
private fun BernRouteText(text: String, style: TextStyle, color: Color, lines: Int?, route: BernLitRoute) {
    val laid = remember { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
    val frame = remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    if (route.moving) androidx.compose.runtime.LaunchedEffect(route) {
        var drawn = route.place()
        while (true) androidx.compose.runtime.withFrameNanos {
            val place = route.place()
            // Sixty times a second is enough, whatever the screen can do.
            if (kotlin.math.abs(place - drawn) >= BERN_LIT_STEP && it - frame.longValue >= 15_000_000L) {
                drawn = place
                frame.longValue = it
            }
        }
    }
    val most = lines ?: Int.MAX_VALUE
    val overflow = if (lines != null) TextOverflow.Ellipsis else TextOverflow.Clip
    androidx.compose.foundation.layout.Box {
        Text(
            text, Modifier.graphicsLayer { alpha = 0.4f }, style = style, color = color, maxLines = most,
            overflow = overflow, onTextLayout = { laid.value = it },
        )
        Text(
            text,
            Modifier.graphicsLayer {
                frame.longValue
                clip = true
                shape = BernLitCut(laid.value, text, route.place())
            },
            style = style, color = color, maxLines = most, overflow = overflow,
        )
    }
}

private const val BERN_STREAM_SLICE_CHARS = 3
private const val BERN_STREAM_STAGGER_NS = 16_000_000L
private const val BERN_STREAM_MAX_BURST_NS = 120_000_000L
private const val BERN_STREAM_DURATION_NS = 280_000_000L

private class BernStreamingSlice(
    var start: Int,
    var end: Int,
    val startNanos: Long,
)

private class BernStreamingState {
    var mounted: Boolean = false
    var lastText: String = ""
    var lastStreaming: Boolean = false
    var committedCount: Int = 0
    val slices: ArrayList<BernStreamingSlice> = ArrayList()
    var slicesVersion: Int = 0
    var loopFinished: Boolean = true
}

private fun bernSnapUtf16Boundary(text: String, index: Int): Int {
    val clamped = index.coerceIn(0, text.length)
    if (clamped > 0 && clamped < text.length &&
        Character.isLowSurrogate(text[clamped]) &&
        Character.isHighSurrogate(text[clamped - 1])
    ) {
        return clamped - 1
    }
    return clamped
}

private fun bernAdvanceCodePoints(text: String, start: Int, count: Int): Int {
    var pos = start
    var left = count
    while (left > 0 && pos < text.length) {
        pos += Character.charCount(Character.codePointAt(text, pos))
        left -= 1
    }
    return pos
}

private fun bernStreamingAlpha(nowNanos: Long, startNanos: Long): Float {
    val elapsed = nowNanos - startNanos
    if (elapsed <= 0L) return 0f
    if (elapsed >= BERN_STREAM_DURATION_NS) return 1f
    val p = elapsed.toFloat() / BERN_STREAM_DURATION_NS.toFloat()
    val inv = 1f - p
    return 1f - inv * inv * inv
}

@Composable
fun bernResolvedTextColor(color: Color, style: TextStyle): Color = when {
    color != Color.Unspecified -> color
    style.color != Color.Unspecified -> style.color
    LocalTextStyle.current.color != Color.Unspecified -> LocalTextStyle.current.color
    else -> LocalContentColor.current
}

/// `Text(streaming:)`: fades newly appended 3-character slices in with a 16 ms
/// staggered wave (120 ms burst cap) and a 280 ms cubic ease-out, preserving
/// existing inline styles on `base`. Returns `base` directly when idle, when
/// `streaming` is false on initial mount, or under reduced motion.
@Composable
fun rememberBernStreamingText(
    base: AnnotatedString,
    streaming: Boolean,
    baseColor: Color,
): AnnotatedString {
    val reduced = bernReduceMotion()
    val state = remember { BernStreamingState() }
    var frameNanos by remember { mutableLongStateOf(0L) }

    val text = base.text
    val now = System.nanoTime()

    if (!state.mounted) {
        state.mounted = true
        state.lastText = text
        state.lastStreaming = streaming
        if (!streaming || reduced || text.isEmpty()) {
            state.committedCount = text.length
            state.slices.clear()
        } else {
            state.committedCount = 0
            state.slices.clear()
            val maxStart = now + BERN_STREAM_MAX_BURST_NS
            var pos = 0
            while (pos < text.length) {
                val next = bernAdvanceCodePoints(text, pos, BERN_STREAM_SLICE_CHARS)
                val startAt = if (state.slices.isEmpty()) now
                else minOf(maxStart, maxOf(now, state.slices.last().startNanos + BERN_STREAM_STAGGER_NS))
                state.slices.add(BernStreamingSlice(pos, next, startAt))
                pos = next
            }
        }
    } else if (reduced) {
        if (state.slices.isNotEmpty() || state.committedCount != text.length || state.lastText != text || state.lastStreaming != streaming) {
            state.lastText = text
            state.lastStreaming = streaming
            state.committedCount = text.length
            state.slices.clear()
        }
    } else if (text != state.lastText || streaming != state.lastStreaming) {
        val textChanged = text != state.lastText
        state.lastText = text
        state.lastStreaming = streaming
        if (!streaming) {
            if (textChanged) {
                state.committedCount = text.length
                state.slices.clear()
            }
        } else {
            val newLen = text.length
            while (state.slices.isNotEmpty() && bernStreamingAlpha(now, state.slices.first().startNanos) >= 1f) {
                state.committedCount = minOf(state.slices.first().end, newLen)
                state.slices.removeAt(0)
            }
            state.committedCount = bernSnapUtf16Boundary(text, minOf(state.committedCount, newLen))
            var cursor = state.committedCount
            val kept = ArrayList<BernStreamingSlice>(state.slices.size)
            for (slice in state.slices) {
                val s = bernSnapUtf16Boundary(text, maxOf(cursor, minOf(slice.start, newLen)))
                val e = bernSnapUtf16Boundary(text, minOf(slice.end, newLen))
                if (e > s) {
                    slice.start = s
                    slice.end = e
                    kept.add(slice)
                    cursor = e
                }
            }
            state.slices.clear()
            state.slices.addAll(kept)
            if (cursor < newLen) {
                val maxStart = now + BERN_STREAM_MAX_BURST_NS
                var pos = cursor
                while (pos < newLen) {
                    val next = bernAdvanceCodePoints(text, pos, BERN_STREAM_SLICE_CHARS)
                    val startAt = if (state.slices.isEmpty()) now
                    else minOf(maxStart, maxOf(now, state.slices.last().startNanos + BERN_STREAM_STAGGER_NS))
                    state.slices.add(BernStreamingSlice(pos, next, startAt))
                    pos = next
                }
            }
            if (state.slices.isEmpty()) {
                state.committedCount = newLen
            }
        }
    }

    if (state.slices.isNotEmpty()) {
        if (state.loopFinished) {
            state.loopFinished = false
            state.slicesVersion += 1
        }
        LaunchedEffect(state.slicesVersion) {
            try {
                while (state.slices.isNotEmpty()) {
                    val tick = withFrameNanos { System.nanoTime() }
                    while (state.slices.isNotEmpty() && bernStreamingAlpha(tick, state.slices.first().startNanos) >= 1f) {
                        state.committedCount = minOf(state.slices.first().end, state.lastText.length)
                        state.slices.removeAt(0)
                    }
                    if (state.slices.isEmpty()) {
                        state.committedCount = state.lastText.length
                    }
                    frameNanos = if (tick == frameNanos) tick + 1L else tick
                }
            } finally {
                state.loopFinished = true
            }
        }
    } else {
        state.loopFinished = true
    }

    if (state.slices.isEmpty()) return base

    val currentNow = maxOf(frameNanos, now)
    return buildAnnotatedString {
        append(base)
        for (slice in state.slices) {
            val s = bernSnapUtf16Boundary(text, slice.start)
            val e = bernSnapUtf16Boundary(text, slice.end)
            if (e > s) {
                val alpha = bernStreamingAlpha(currentNow, slice.startNanos)
                addStyle(SpanStyle(color = baseColor.copy(alpha = baseColor.alpha * alpha)), s, e)
            }
        }
    }
}

/// A `Text`: at most `lines` lines, the last ending with an ellipsis. `lit`
/// is read as it draws: reading it here neither composes nor lays out
/// anything. With `litPath` at zero or above it moves along that route.
@Composable
fun BernText(
    text: String, style: TextStyle, color: Color, lines: Int? = null, lit: (() -> Double)? = null,
    litPath: (() -> String)? = null, litClock: (() -> Double)? = null, litSince: (() -> Double)? = null,
    streaming: Boolean = false,
) {
    if (lit != null && litPath != null && lit() >= 0) {
        val path = litPath()
        val clock = litClock?.invoke() ?: 0.0
        val since = litSince?.invoke() ?: 0.0
        val route = remember(path, clock, since) { BernLitRoute(path, clock, since) }
        if (!route.empty) return BernRouteText(text, style, color, lines, route)
    }
    val laid = remember { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
    val base = remember(text) { AnnotatedString(text) }
    val shown = rememberBernStreamingText(base, streaming, bernResolvedTextColor(color, style))
    val modifier = if (lit == null) Modifier else Modifier
        .graphicsLayer {
            compositingStrategy = if (lit() < 0) androidx.compose.ui.graphics.CompositingStrategy.Auto
            else androidx.compose.ui.graphics.CompositingStrategy.Offscreen
        }
        .drawWithContent {
            drawContent()
            val at = lit()
            if (at >= 0) laid.value?.let { bernFade(it, text, at) }
        }
    val maxLines = lines ?: Int.MAX_VALUE
    val overflow = if (lines != null) TextOverflow.Ellipsis else TextOverflow.Clip
    if (shown === base) {
        Text(
            text,
            modifier = modifier,
            style = style,
            color = color,
            maxLines = maxLines,
            overflow = overflow,
            onTextLayout = { laid.value = it },
        )
    } else {
        Text(
            shown,
            modifier = modifier,
            style = style,
            color = color,
            maxLines = maxLines,
            overflow = overflow,
            onTextLayout = { laid.value = it },
        )
    }
}

/// `lit`: what stands after `lit` characters of `text` faded, the edge inside
/// the character `lit` stops in.
private fun androidx.compose.ui.graphics.drawscope.DrawScope.bernFade(
    layout: androidx.compose.ui.text.TextLayoutResult, text: String, lit: Double,
) {
    val whole = lit.toInt()
    if (whole >= text.codePointCount(0, text.length)) return
    val at = text.offsetByCodePoints(0, whole)
    val box = layout.getBoundingBox(at)
    val line = layout.getLineForOffset(at)
    val end = box.left + box.width * (lit - whole).toFloat()
    val faded = Color.Black.copy(alpha = 0.4f)
    val top = layout.getLineTop(line)
    val blend = androidx.compose.ui.graphics.BlendMode.DstIn
    drawRect(
        faded,
        androidx.compose.ui.geometry.Offset(end, top),
        androidx.compose.ui.geometry.Size(size.width - end, layout.getLineBottom(line) - top),
        blendMode = blend,
    )
    for (later in line + 1 until layout.lineCount) {
        val from = layout.getLineTop(later)
        drawRect(
            faded,
            androidx.compose.ui.geometry.Offset(0f, from),
            androidx.compose.ui.geometry.Size(size.width, layout.getLineBottom(later) - from),
            blendMode = blend,
        )
    }
}

/// `bold`: the style's weight bold while `on` holds.
fun TextStyle.bernBold(on: Boolean): TextStyle = if (on) copy(fontWeight = FontWeight.Bold) else this

// MARK: - Control shapes

/// `shape: capsule` and `height` of a system control: Material's buttons
/// are capsules already; a height sets the control's own.
class BernShape(val capsule: Boolean, val height: Dp?)

/// The size of an icon set at `points`: Material's icons leave a sixth of
/// their box free, as a symbol's line does.
fun bernIconSize(points: Float): Dp = (points * 1.2f).dp

/// A picker option's name for external entries: an enum's variant name,
/// else the value as text.
fun bernOptionName(value: Any?): String = when (value) {
    null -> ""
    is Enum<*> -> value.name
    else -> value.toString()
}

// MARK: - Reduced motion

/// `reduce_motion`: while an element holding it is shown and it is true,
/// the whole application runs with reduced motion, as when the system
/// turns animations off. Each is one state: every animated element reads
/// them as it is composed.
object BernMotionState {
    private val holders = HashMap<Any, Boolean>()
    var reduced by mutableStateOf(false)
        private set
    /// The system turned animations off, read when the app starts and
    /// each time it comes back to the front.
    var system by mutableStateOf(false)
        private set
    /// Thread-safe snapshot for background workers that must not read
    /// Compose state off the main thread.
    @Volatile
    private var reducedSnapshot = false
    @Volatile
    private var systemSnapshot = false
    val constrainedSnapshot: Boolean
        get() = BernHost.lowRam || reducedSnapshot || systemSnapshot

    private fun syncConstrained() {
        reducedSnapshot = reduced
        systemSnapshot = system
        BernPictures.setConstrained(constrainedSnapshot)
    }

    fun set(token: Any, on: Boolean) {
        if (holders.put(token, on) != on) {
            reduced = holders.values.any { it }
            syncConstrained()
        }
    }

    fun remove(token: Any) {
        if (holders.remove(token) != null) {
            reduced = holders.values.any { it }
            syncConstrained()
        }
    }

    fun readSystem(context: android.content.Context) {
        val off = android.provider.Settings.Global.getFloat(
            context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
        ) == 0f
        if (off != system) system = off
        syncConstrained()
    }
}

@Composable
fun BernReduceMotion(on: Boolean) {
    val token = remember { Any() }
    SideEffect { BernMotionState.set(token, on) }
    DisposableEffect(token) { onDispose { BernMotionState.remove(token) } }
}

// MARK: - Stacks

/// A `Stack` with a style's surface — its background, the color of text
/// and icons in it, and corners that clip its layers — or one that takes
/// no input (`enabled: false`): a cover above its layers takes every
/// touch, and the layers stay as they are.
@androidx.compose.ui.UiComposable
@Composable
fun BernStack(
    modifier: Modifier,
    alignment: Alignment,
    style: BernStyle? = null,
    enabled: Boolean = true,
    content: @Composable @androidx.compose.ui.UiComposable BoxScope.() -> Unit,
) {
    val palette = bernPalette()
    var surface = modifier
    val shape = style?.corner?.let { RoundedCornerShape(it.dp) }
    var foreground: Color? = null
    if (style != null) {
        val (look, motion) = if (style.hover != null) {
            val interaction = remember { BernInteractions() }
            val activeHover = enabled && interaction.hovered
            surface = surface.hoverable(interaction, enabled = enabled)
            style.look(false, activeHover, false, enabled)
        } else {
            style.base to style.settle
        }
        // Transform and shadow sit outside the corner clip so the shadow
        // is not clipped to the rounded shape and scales with the stack.
        if (style.hasTransform) {
            surface = surface.bernTransform(look, motion)
        }
        if (style.hasShadow) {
            surface = surface.bernShadow(look, motion, shape ?: RectangleShape)
        }
        if (shape != null) surface = surface.clip(shape)
        look.background?.let { surface = surface.background(palette.color(it)) }
        look.border?.let {
            surface = surface.border(look.borderWidth.dp, palette.color(it), shape ?: RectangleShape)
        }
        foreground = look.foreground?.let(palette::color)
    }
    Box(surface, contentAlignment = alignment) {
        if (foreground != null) {
            CompositionLocalProvider(LocalContentColor provides foreground, LocalBernFlex provides null) { content() }
        } else {
            CompositionLocalProvider(LocalBernFlex provides null) { content() }
        }
        if (!enabled) {
            Box(
                Modifier.matchParentSize().pointerInput(Unit) {
                    awaitPointerEventScope {
                        while (true) {
                            awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
                        }
                    }
                },
            )
        }
    }
}

// MARK: - Scenes

/// `ScaleBox`: its children stacked from the top leading corner in a
/// space of `width` × `height`, scaled as a whole to fit the room it is
/// given and centered there; what stands outside the box is clipped. The
/// scene's layers learn the room around the scene, which a layer that
/// bleeds reaches into.
@Composable
fun BernScaleBox(width: Dp, height: Dp, content: @Composable () -> Unit) {
    SubcomposeLayout(Modifier.clipToBounds()) { constraints ->
        val w = width.roundToPx().coerceAtLeast(1)
        val h = height.roundToPx().coerceAtLeast(1)
        val scale = when {
            constraints.hasBoundedWidth && constraints.hasBoundedHeight ->
                min(constraints.maxWidth.toFloat() / w, constraints.maxHeight.toFloat() / h)
            constraints.hasBoundedWidth -> constraints.maxWidth.toFloat() / w
            constraints.hasBoundedHeight -> constraints.maxHeight.toFloat() / h
            else -> 1f
        }
        val outWidth = if (constraints.hasBoundedWidth) constraints.maxWidth else (w * scale).roundToInt()
        val outHeight = if (constraints.hasBoundedHeight) constraints.maxHeight else (h * scale).roundToInt()
        val fits = scale > 0f && scale.isFinite()
        val room = BernSceneRoom(
            width = width,
            height = height,
            x = if (fits) ((outWidth / scale - w) / 2f).coerceAtLeast(0f).toDp() else 0.dp,
            y = if (fits) ((outHeight / scale - h) / 2f).coerceAtLeast(0f).toDp() else 0.dp,
        )
        val placeable = subcompose(Unit) {
            // A scene has no safe area: its layers bleed by `Positioned`.
            CompositionLocalProvider(LocalBernSceneRoom provides room, LocalBernSafeArea provides null) {
                Box(contentAlignment = Alignment.TopStart) { content() }
            }
        }.first().measure(Constraints.fixed(w, h))
        layout(outWidth, outHeight) {
            placeable.placeWithLayer(0, 0) {
                transformOrigin = TransformOrigin(0f, 0f)
                scaleX = scale
                scaleY = scale
                translationX = (outWidth - w * scale) / 2f
                translationY = (outHeight - h * scale) / 2f
            }
        }
    }
}

/// A `ScaleBox` scene's size and the room the box has around it on each
/// side; none inside a layer, which places its own layers in its space.
@Immutable
data class BernSceneRoom(val width: Dp, val height: Dp, val x: Dp, val y: Dp)

val LocalBernSceneRoom = compositionLocalOf<BernSceneRoom?> { null }

/// Where a layer that bleeds is going (its place before any motion) and
/// whether it bleeds there, with the motion its sides follow.
@Immutable
data class BernBleed(val on: Boolean, val x: Dp, val y: Dp, val width: Dp, val height: Dp, val motion: BernMotion?)

/// How far a side of a layer reaches past its scene, moving on the layer's
/// motion. Returned as a `State<Dp>` so `BernPositioned` defers reads to the
/// layout phase without recomposing its subtree every animation frame.
@Composable
private fun bernBleedSideState(target: Dp, motion: BernMotion?): State<Dp> {
    if (motion == null || bernReduceMotion()) return rememberUpdatedState(target.coerceAtLeast(0.dp))
    return animateDpAsState(target.coerceAtLeast(0.dp), motion.spec(), label = "bleed")
}

/// `Positioned`: its content in the rectangle `x`, `y`, `width`,
/// `height` of the space it stands in, centered there. It takes all the
/// room its stack offers, as a layer does. With `bleed`, each side that
/// reaches its scene's edge continues to the edge of the room around the
/// scene.
@Composable
fun BernPositioned(x: Dp, y: Dp, width: Dp, height: Dp, bleed: BernBleed? = null, content: @Composable () -> Unit) {
    val room = LocalBernSceneRoom.current?.takeIf { bleed?.on == true }
    val half = 0.5.dp
    val leftState = bernBleedSideState(if (room != null && bleed!!.x <= half) room.x else 0.dp, bleed?.motion)
    val rightState = bernBleedSideState(if (room != null && bleed!!.x + bleed.width >= room.width - half) room.x else 0.dp, bleed?.motion)
    val topState = bernBleedSideState(if (room != null && bleed!!.y <= half) room.y else 0.dp, bleed?.motion)
    val bottomState = bernBleedSideState(if (room != null && bleed!!.y + bleed.height >= room.height - half) room.y else 0.dp, bleed?.motion)
    Layout(content = {
        Box(contentAlignment = Alignment.Center) {
            // The layer's own layers are placed in its space.
            CompositionLocalProvider(LocalBernSceneRoom provides null) { content() }
        }
    }) { measurables, constraints ->
        val left = leftState.value.coerceAtLeast(0.dp)
        val right = rightState.value.coerceAtLeast(0.dp)
        val top = topState.value.coerceAtLeast(0.dp)
        val bottom = bottomState.value.coerceAtLeast(0.dp)
        val w = (width + left + right).roundToPx().coerceAtLeast(0)
        val h = (height + top + bottom).roundToPx().coerceAtLeast(0)
        val atX = (x - left).roundToPx()
        val atY = (y - top).roundToPx()
        val placeable = measurables.first().measure(Constraints.fixed(w, h))
        val outWidth = if (constraints.hasBoundedWidth) constraints.maxWidth else max(0, atX + w)
        val outHeight = if (constraints.hasBoundedHeight) constraints.maxHeight else max(0, atY + h)
        layout(outWidth, outHeight) { placeable.place(atX, atY) }
    }
}

/// State-deferred overload of `BernPositioned`: reads animated coordinates and
/// sizes in the layout phase to avoid per-frame parent recomposition.
@Composable
fun BernPositioned(
    x: State<Dp>,
    y: State<Dp>,
    width: State<Dp>,
    height: State<Dp>,
    bleed: BernBleed? = null,
    content: @Composable () -> Unit,
) {
    val room = LocalBernSceneRoom.current?.takeIf { bleed?.on == true }
    val half = 0.5.dp
    val leftState = bernBleedSideState(if (room != null && bleed!!.x <= half) room.x else 0.dp, bleed?.motion)
    val rightState = bernBleedSideState(if (room != null && bleed!!.x + bleed.width >= room.width - half) room.x else 0.dp, bleed?.motion)
    val topState = bernBleedSideState(if (room != null && bleed!!.y <= half) room.y else 0.dp, bleed?.motion)
    val bottomState = bernBleedSideState(if (room != null && bleed!!.y + bleed.height >= room.height - half) room.y else 0.dp, bleed?.motion)
    Layout(content = {
        Box(contentAlignment = Alignment.Center) {
            CompositionLocalProvider(LocalBernSceneRoom provides null) { content() }
        }
    }) { measurables, constraints ->
        val left = leftState.value.coerceAtLeast(0.dp)
        val right = rightState.value.coerceAtLeast(0.dp)
        val top = topState.value.coerceAtLeast(0.dp)
        val bottom = bottomState.value.coerceAtLeast(0.dp)
        val w = (width.value.coerceAtLeast(0.dp) + left + right).roundToPx().coerceAtLeast(0)
        val h = (height.value.coerceAtLeast(0.dp) + top + bottom).roundToPx().coerceAtLeast(0)
        val atX = (x.value - left).roundToPx()
        val atY = (y.value - top).roundToPx()
        val placeable = measurables.first().measure(Constraints.fixed(w, h))
        val outWidth = if (constraints.hasBoundedWidth) constraints.maxWidth else max(0, atX + w)
        val outHeight = if (constraints.hasBoundedHeight) constraints.maxHeight else max(0, atY + h)
        layout(outWidth, outHeight) { placeable.place(atX, atY) }
    }
}

/// `Marquee`: in `ticker` mode (default), its content at its natural width
/// runs from beyond the right edge to beyond the left one every `duration`
/// seconds, starting `phase` of the way; with reduced motion it stands still
/// at 28% of the width and text carries a dark shadow. In `overflow` mode, it
/// only scrolls when the single-line content exceeds the viewport width,
/// otherwise aligning statically by `align` without running a frame clock.
@Composable
fun BernMarquee(
    duration: Double,
    phase: Double,
    paused: Boolean,
    opacity: Float,
    mode: String = "ticker",
    align: String = "leading",
    resetKey: String = "",
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val reduce = bernReduceMotion()
    val pageVisible = LocalBernPageVisible.current
    var elapsed by remember { mutableDoubleStateOf(0.0) }
    if (mode == "overflow") {
        var overflows by remember { mutableStateOf(false) }
        val lastOverflows = remember { booleanArrayOf(false) }
        val resetTracker = remember { arrayOf<Any?>(resetKey, false) }
        LaunchedEffect(paused, reduce, pageVisible, overflows, resetKey) {
            if (resetTracker[0] != resetKey || resetTracker[1] != overflows) {
                elapsed = 0.0
                resetTracker[0] = resetKey
                resetTracker[1] = overflows
            }
            if (!overflows || paused || reduce || !pageVisible) return@LaunchedEffect
            val base = elapsed
            val start = withFrameNanos { it }
            while (true) {
                withFrameNanos { now -> elapsed = base + (now - start) / 1e9 }
            }
        }
        Layout(
            content = { Box { content() } },
            modifier = modifier.clipToBounds().graphicsLayer { alpha = opacity.coerceIn(0f, 1f) },
        ) { measurables, constraints ->
            val placeable = measurables.first().measure(Constraints(maxHeight = constraints.maxHeight))
            val width = if (constraints.hasBoundedWidth) constraints.maxWidth else placeable.width
            val height = placeable.height.coerceIn(constraints.minHeight, constraints.maxHeight)
            val dpScale = density.toDouble().coerceAtLeast(0.001)
            val viewportDp = width.toDouble() / dpScale
            val contentDp = placeable.width.toDouble() / dpScale
            val ovDp = contentDp - viewportDp
            val nowOverflows = ovDp > 1.0 && viewportDp > 1.0
            if (lastOverflows[0] != nowOverflows) {
                lastOverflows[0] = nowOverflows
                overflows = nowOverflows
            }
            val ovPx = (placeable.width - width).toDouble()
            val y = ((height - placeable.height) / 2).coerceAtLeast(0)
            layout(width, height) {
                placeable.placeWithLayer(0, y) {
                    translationX = if (!nowOverflows) {
                        val slack = (width - placeable.width).coerceAtLeast(0)
                        when (align) {
                            "center" -> slack * 0.5f
                            "trailing" -> slack.toFloat()
                            else -> 0f
                        }
                    } else if (reduce) {
                        0f
                    } else {
                        val d = max(1.0, duration)
                        val hold = (d * 0.16).coerceIn(0.45, 1.2)
                        val budget = max(0.6, d - 2.0 * hold)
                        val travel = max(0.5, min(budget, ovDp / 28.0))
                        val cycle = 2.0 * hold + 2.0 * travel
                        val rawPos = elapsed % cycle
                        val pos = if (rawPos < 0.0) rawPos + cycle else rawPos
                        val u = when {
                            pos < hold -> 0.0
                            pos < hold + travel -> (pos - hold) / travel
                            pos < 2.0 * hold + travel -> 1.0
                            else -> 1.0 - (pos - 2.0 * hold - travel) / travel
                        }
                        val eased = u * u * (3.0 - 2.0 * u)
                        (-ovPx * eased).toFloat()
                    }
                }
            }
        }
        return
    }
    val tickerReset = remember { arrayOf(resetKey) }
    LaunchedEffect(paused, reduce, pageVisible, resetKey) {
        if (tickerReset[0] != resetKey) {
            elapsed = 0.0
            tickerReset[0] = resetKey
        }
        if (paused || reduce || !pageVisible) return@LaunchedEffect
        val base = elapsed
        val start = withFrameNanos { it }
        while (true) {
            withFrameNanos { now -> elapsed = base + (now - start) / 1e9 }
        }
    }
    val density = LocalDensity.current
    val shadow = remember(density) { Shadow(Color.Black, Offset(0f, with(density) { 1.dp.toPx() }), with(density) { 1.dp.toPx() }) }
    Layout(
        content = { CompositionLocalProvider(LocalBernTextShadow provides shadow) { Box { content() } } },
        modifier = modifier.clipToBounds().graphicsLayer { alpha = opacity.coerceIn(0f, 1f) },
    ) { measurables, constraints ->
        val placeable = measurables.first().measure(Constraints(maxHeight = constraints.maxHeight))
        val width = if (constraints.hasBoundedWidth) constraints.maxWidth else placeable.width
        val height = placeable.height.coerceIn(constraints.minHeight, constraints.maxHeight)
        layout(width, height) {
            placeable.placeWithLayer(0, 0) {
                translationX = if (reduce) {
                    width * 0.28f
                } else {
                    val progress = ((phase + elapsed / max(0.001, duration)) % 1.0).toFloat()
                    width - (width + placeable.width) * progress
                }
            }
        }
    }
}

/// `Accordion`: columns side by side, one open into the width the others
/// leave; each closed column is `collapsedWidth` wide. A weight from 0 to
/// 1 per column follows the selection with `motion`, so an interrupted
/// change keeps every column's width; the widths always fill the row.
/// Each column is clipped to `corner`.
@Composable
fun BernAccordion(
    count: Int,
    selected: Int,
    collapsedWidth: Dp,
    gap: Dp,
    height: Dp?,
    corner: Dp,
    motion: BernMotion?,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val columns = count.coerceAtLeast(0)
    val selection = selected.coerceIn(0, max(0, columns - 1))
    val reduce = bernReduceMotion()
    val weights = remember(columns) { List(columns) { Animatable(if (it == selection) 1f else 0f) } }
    LaunchedEffect(selection, columns) {
        weights.forEachIndexed { index, weight ->
            val target = if (index == selection) 1f else 0f
            launch {
                if (motion == null || reduce) weight.snapTo(target) else weight.animateTo(target, motion.spec())
            }
        }
    }
    val shape = remember(corner) { RoundedCornerShape(corner) }
    val sized = if (height == null) modifier.fillMaxSize() else modifier.fillMaxWidth().height(height)
    Layout(content, sized) { measurables, constraints ->
        val n = measurables.size
        val gapPx = gap.toPx()
        val heightPx = constraints.constrainHeight(height?.roundToPx()
            ?: if (constraints.hasBoundedHeight) constraints.maxHeight else 560.dp.roundToPx())
        val total = if (constraints.hasBoundedWidth) {
            constraints.maxWidth.toFloat()
        } else {
            collapsedWidth.toPx() * n + gapPx * max(0, n - 1)
        }
        val available = max(0f, total - gapPx * max(0, n - 1))
        val collapsed = if (n > 0) min(collapsedWidth.toPx(), available / n) else 0f
        val extra = max(0f, available - collapsed * n)
        // Read animated weights exclusively during layout using a primitive array.
        val widths = FloatArray(n)
        var sum = 0f
        for (index in 0 until n) {
            val w = max(0f, collapsed + extra * (weights.getOrNull(index)?.value ?: 0f))
            widths[index] = w
            sum += w
        }
        // A spring overshooting zero still fits the row.
        if (sum > 0f) {
            val scale = available / sum
            for (index in 0 until n) widths[index] *= scale
        }
        val placeables = measurables.mapIndexed { index, measurable ->
            measurable.measure(Constraints.fixed(widths[index].roundToInt(), heightPx))
        }
        layout(total.roundToInt(), heightPx) {
            var x = 0f
            placeables.forEachIndexed { index, placeable ->
                placeable.placeWithLayer(x.roundToInt(), 0) {
                    this.shape = shape
                    clip = true
                }
                x += widths[index] + gapPx
            }
        }
    }
}

/// `Flow`: items at their own width from the leading edge, or from `align`,
/// wrapping onto a new row where the width runs out; each row centres its
/// items, and a spacer (`weight`) takes the room left on its row.
@OptIn(ExperimentalLayoutApi::class)
@androidx.compose.ui.UiComposable
@Composable
fun BernFlow(gap: Dp, align: Alignment.Horizontal = Alignment.Start, content: @Composable @androidx.compose.ui.UiComposable FlowRowScope.() -> Unit) {
    FlowRow(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(gap, align),
        verticalArrangement = Arrangement.spacedBy(gap),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) { content() }
}

internal data class BernRowData(
    val weight: Float = 0f,
    val fill: Boolean = true,
    val align: Alignment.Vertical? = null,
    val alignmentLine: AlignmentLine? = null,
    val alignmentLineBlock: ((Measured) -> Int)? = null,
    val spacer: Boolean = false,
    val divider: Boolean = false,
    val yields: Boolean = false,
    val ellipsizes: Boolean = false,
    val keeps: Boolean = false,
    val maxWidth: Dp = Dp.Unspecified,
) {
    fun linePosition(placeable: Placeable): Int = when {
        alignmentLineBlock != null -> alignmentLineBlock.invoke(placeable)
        alignmentLine != null -> placeable[alignmentLine]
        else -> AlignmentLine.Unspecified
    }
}

private object BernRowSpacerModifier : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(spacer = true)
}

private object BernRowDividerModifier : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(divider = true)
}

private object BernRowYieldsModifier : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(yields = true)
}

private object BernRowEllipsizesModifier : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(yields = true, ellipsizes = true)
}

private object BernRowKeepsModifier : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(keeps = true)
}

private data class BernRowMaxWidthModifier(val maxWidth: Dp) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(maxWidth = maxWidth)
}

private data class BernRowWeightModifier(val weight: Float, val fill: Boolean) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(weight = weight, fill = fill)
}

private data class BernRowAlignModifier(val align: Alignment.Vertical) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(align = align)
}

private data class BernRowLineModifier(val line: HorizontalAlignmentLine) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(alignmentLine = line, alignmentLineBlock = null)
}

private class BernRowLineBlockModifier(val block: (Measured) -> Int) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? BernRowData) ?: BernRowData()).copy(alignmentLine = null, alignmentLineBlock = block)

    override fun equals(other: Any?): Boolean =
        other is BernRowLineBlockModifier && other.block === block

    override fun hashCode(): Int = block.hashCode()
}

/// Marks a `Spacer` in a `BernRow`: when the row is too narrow, yielding words
/// before a single spacer give way before anything after it.
fun Modifier.bernRowSpacer(): Modifier = this.then(BernRowSpacerModifier)

/// Marks a `Divider` in a `BernRow`: it takes its thickness along the row,
/// never drives the row's height from a bounded parent constraint, and fills
/// the row's final height once the other children are measured.
fun Modifier.bernRowDivider(): Modifier = this.then(BernRowDividerModifier)

/// Marks a direct `BernRow` child whose words can give up width when the row
/// is narrower than its unweighted items, leaving controls at their own width;
/// `ellipsizes` items (with `lines`) truncate before unclamped labels wrap.
fun Modifier.bernRowYields(ellipsizes: Boolean = false): Modifier =
    this.then(if (ellipsizes) BernRowEllipsizesModifier else BernRowYieldsModifier)

/// Marks a weighted `BernRow` child that only fills width through `Spacer`s
/// inside it: beside a spacer of the row it keeps its own natural width first
/// and only shares what is left, instead of splitting from zero with spacers.
fun Modifier.bernRowKeeps(): Modifier = this.then(BernRowKeepsModifier)

/// Informs an enclosing `BernRow` of a weighted child's `max_width` cap so the
/// row does not force `minWidth > maxWidth` and returns excess room to siblings.
fun Modifier.bernRowMaxWidth(max: Dp): Modifier =
    if (max != Dp.Unspecified && max > 0.dp) this.then(BernRowMaxWidthModifier(max)) else this

internal object BernRowScopeInstance : RowScope {
    override fun Modifier.weight(weight: Float, fill: Boolean): Modifier =
        this.then(BernRowWeightModifier(weight, fill))

    override fun Modifier.align(alignment: Alignment.Vertical): Modifier =
        this.then(BernRowAlignModifier(alignment))

    override fun Modifier.alignBy(alignmentLine: HorizontalAlignmentLine): Modifier =
        this.then(BernRowLineModifier(alignmentLine))

    override fun Modifier.alignByBaseline(): Modifier =
        alignBy(FirstBaseline)

    override fun Modifier.alignBy(alignmentLineBlock: (Measured) -> Int): Modifier =
        this.then(BernRowLineBlockModifier(alignmentLineBlock))
}

private fun IntrinsicMeasurable.bernIntrinsicWidth(max: Boolean, height: Int): Int =
    try {
        (if (max) maxIntrinsicWidth(height) else minIntrinsicWidth(height)).coerceAtLeast(0)
    } catch (_: IllegalStateException) {
        0
    }

private fun IntrinsicMeasurable.bernIntrinsicHeight(max: Boolean, width: Int): Int =
    try {
        (if (max) maxIntrinsicHeight(width) else minIntrinsicHeight(width)).coerceAtLeast(0)
    } catch (_: IllegalStateException) {
        0
    }

private fun bernShareWidths(indices: List<Int>, weights: LongArray, budget: Int, out: IntArray) {
    var left = budget.coerceAtLeast(0)
    var remaining = indices.sumOf { weights[it] }
    for (index in indices) {
        val w = weights[index]
        val share = if (remaining > 0L && left > 0) {
            ((left.toLong() * w + remaining / 2L) / remaining).toInt().coerceIn(0, left)
        } else {
            0
        }
        out[index] = share
        left -= share
        remaining -= w
    }
}

/// Shares `free` across the weighted children of a `BernRow`: each child starts
/// from `kept[i]` (its natural width when it only fills through inner spacers
/// beside a spacer of this row, its `maxWidth` cap beside a spacer, or `0`
/// otherwise) and receives a share of what remains by weight without exceeding
/// `caps[i]`. Excess above a capped child is redistributed to uncapped weighted
/// siblings. When `free` cannot cover what is kept, spacers and other
/// zero-kept items get `0` and kept items shrink in proportion.
private fun bernShareWeighted(
    weighted: List<Int>,
    data: Array<BernRowData?>,
    kept: IntArray,
    caps: IntArray,
    free: Int,
    out: IntArray,
) {
    if (weighted.isEmpty()) return
    val keptTotal = weighted.sumOf { kept[it].toLong() }
    if (keptTotal >= free.toLong()) {
        val keptItems = weighted.filter { kept[it] > 0 }
        val keptWeights = LongArray(out.size) { kept[it].toLong() }
        for (i in weighted) out[i] = 0
        if (keptItems.isNotEmpty()) bernShareWidths(keptItems, keptWeights, free, out)
        for (i in weighted) out[i] = min(out[i], caps[i])
        return
    }
    for (i in weighted) out[i] = min(kept[i], caps[i])
    var spare = (free.toLong() - weighted.sumOf { out[it].toLong() }).coerceAtLeast(0L).toInt()
    val active = weighted.filterTo(ArrayList(weighted.size)) { out[it] < caps[it] }
    while (spare > 0 && active.isNotEmpty()) {
        var remainingWeight = active.sumOf { data[it]!!.weight.toDouble() }
        if (remainingWeight <= 0.0) break
        var distributed = 0
        var cappedAny = false
        var leftInPass = spare
        for (i in active) {
            val w = data[i]!!.weight.toDouble()
            val room = (caps[i] - out[i]).coerceAtLeast(0)
            val want = if (remainingWeight > 0.0 && leftInPass > 0) {
                (leftInPass * w / remainingWeight).roundToInt().coerceIn(0, leftInPass)
            } else {
                0
            }
            val take = min(want, room)
            out[i] += take
            distributed += take
            leftInPass -= want
            remainingWeight -= w
            if (out[i] >= caps[i]) cappedAny = true
        }
        spare -= distributed
        if (!cappedAny || distributed == 0) break
        active.retainAll { out[it] < caps[it] }
    }
}

private fun bernOfferUnweighted(
    n: Int,
    data: Array<BernRowData?>,
    ideal: IntArray,
    room: Int,
): IntArray {
    val offered = ideal.copyOf()
    val unweighted = (0 until n).filter { (data[it]?.weight ?: 0f) <= 0f }
    val used = unweighted.sumOf { ideal[it].toLong() }
    if (used <= room.toLong()) return offered

    val weights = LongArray(n) { ideal[it].toLong() }
    val spacers = (0 until n).filter { data[it]?.spacer == true }
    val yielding = unweighted.filter { data[it]?.yields == true && ideal[it] > 0 }
    val firm = unweighted.filter { data[it]?.yields != true && ideal[it] > 0 }
    fun byEllipsis(items: List<Int>): List<List<Int>> =
        listOf(items.filter { data[it]?.ellipsizes == true }, items.filter { data[it]?.ellipsizes != true })
    val pools: List<List<Int>> = if (spacers.size == 1 && yielding.any { it < spacers[0] }) {
        val at = spacers[0]
        byEllipsis(yielding.filter { it < at }) + byEllipsis(yielding.filter { it > at }) + listOf(firm)
    } else {
        byEllipsis(yielding) + listOf(firm)
    }
    var missing = used - room.toLong()
    for (pool in pools) {
        if (missing <= 0L || pool.isEmpty()) continue
        val poolTotal = pool.sumOf { offered[it].toLong() }
        if (missing >= poolTotal) {
            for (index in pool) offered[index] = 0
            missing -= poolTotal
        } else {
            bernShareWidths(pool, weights, (poolTotal - missing).toInt(), offered)
            missing = 0L
        }
    }
    return offered
}

/// A `Row`, laid out as rows are on the other targets: while the unweighted
/// items fit, each gets its natural width and weighted items share what is
/// left. When the row is too narrow, controls keep their width while yielding
/// words share the deficit in proportion to their natural width (leading words
/// before a single spacer first), instead of Compose's greedy left-to-right
/// pass starving trailing items down to a single character's width.
@androidx.compose.ui.UiComposable
@Composable
fun BernRow(
    modifier: Modifier = Modifier,
    gap: Dp = 8.dp,
    verticalAlignment: Alignment.Vertical = Alignment.CenterVertically,
    content: @Composable @androidx.compose.ui.UiComposable RowScope.() -> Unit,
) {
    val policy = remember(gap, verticalAlignment) {
        object : MeasurePolicy {
            override fun MeasureScope.measure(
                measurables: List<Measurable>,
                constraints: Constraints,
            ): MeasureResult {
                val n = measurables.size
                if (n == 0) return layout(constraints.minWidth, constraints.minHeight) {}
                val gapPx = gap.roundToPx()
                val totalGap = (gapPx.toLong() * (n - 1)).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                val data = Array(n) { measurables[it].parentData as? BernRowData }
                val placeables = arrayOfNulls<Placeable>(n)
                val dividerMaxW = IntArray(n) { -1 }
                val childMaxH = constraints.maxHeight
                if (!constraints.hasBoundedWidth) {
                    val unbounded = Constraints(minWidth = 0, maxWidth = Constraints.Infinity, minHeight = 0, maxHeight = childMaxH)
                    for (i in 0 until n) {
                        if (data[i]?.divider == true) {
                            dividerMaxW[i] = Constraints.Infinity
                        } else {
                            placeables[i] = measurables[i].measure(unbounded)
                        }
                    }
                } else {
                    val room = (constraints.maxWidth - totalGap).coerceAtLeast(0)
                    val intrinsicH = if (constraints.hasFixedHeight) childMaxH else Constraints.Infinity
                    val ideal = IntArray(n) { i ->
                        if ((data[i]?.weight ?: 0f) <= 0f) measurables[i].bernIntrinsicWidth(max = true, intrinsicH) else 0
                    }
                    var unweightedIdeal = 0L
                    for (i in 0 until n) if ((data[i]?.weight ?: 0f) <= 0f) unweightedIdeal += ideal[i]
                    val offered = if (unweightedIdeal > room.toLong()) bernOfferUnweighted(n, data, ideal, room) else null
                    var remainingIdeal = unweightedIdeal
                    var fixedUsed = 0
                    val weighted = ArrayList<Int>(n)
                    for (i in 0 until n) {
                        if ((data[i]?.weight ?: 0f) <= 0f) {
                            val maxW = if (offered != null) {
                                offered[i]
                            } else {
                                // When the unweighted children's intrinsics fit, do not cap a
                                // child to its intrinsic hint: aspect-ratio images and
                                // subcomposed views may report a tiny or zero intrinsic width
                                // under `Constraints.Infinity` while legitimately sizing to
                                // the available row room. Reserve only later unweighted
                                // children's natural widths so they keep their room.
                                remainingIdeal -= ideal[i]
                                val reservedAfter = remainingIdeal.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                                val left = (room - fixedUsed).coerceAtLeast(0)
                                (left - reservedAfter).coerceIn(0, left)
                            }
                            if (data[i]?.divider == true) {
                                dividerMaxW[i] = maxW
                                fixedUsed += ideal[i].coerceAtMost(maxW)
                            } else {
                                val p = measurables[i].measure(
                                    Constraints(minWidth = 0, maxWidth = maxW, minHeight = 0, maxHeight = childMaxH),
                                )
                                placeables[i] = p
                                fixedUsed += p.width
                            }
                        } else {
                            weighted.add(i)
                        }
                    }
                    val free = (room - fixedUsed).coerceAtLeast(0)
                    val hasSpacer = (0 until n).any { data[it]?.spacer == true }
                    val caps = IntArray(n) { i ->
                        val maxW = data[i]?.maxWidth
                        if (maxW != null && maxW != Dp.Unspecified && maxW > 0.dp) maxW.roundToPx() else Int.MAX_VALUE
                    }
                    val kept = IntArray(n) { i ->
                        if (hasSpacer && caps[i] < Int.MAX_VALUE) caps[i]
                        else if (hasSpacer && data[i]?.keeps == true) measurables[i].bernIntrinsicWidth(max = true, intrinsicH)
                        else 0
                    }
                    val weightedShares = IntArray(n)
                    bernShareWeighted(weighted, data, kept, caps, free, weightedShares)
                    for (i in weighted) {
                        val d = data[i]!!
                        val share = weightedShares[i]
                        val capped = caps[i] < Int.MAX_VALUE
                        placeables[i] = measurables[i].measure(
                            Constraints(
                                minWidth = if (d.fill && !capped) share else 0,
                                maxWidth = share,
                                minHeight = 0,
                                maxHeight = childMaxH,
                            ),
                        )
                    }
                }
                var maxChildH = 0
                var beforeBaseline = 0
                var afterBaseline = 0
                var hasNonDivider = false
                for (i in 0 until n) {
                    val p = placeables[i] ?: continue
                    if (data[i]?.spacer != true) hasNonDivider = true
                    maxChildH = max(maxChildH, p.height)
                    val pos = data[i]?.linePosition(p) ?: AlignmentLine.Unspecified
                    if (pos != AlignmentLine.Unspecified) {
                        beforeBaseline = max(beforeBaseline, pos)
                        afterBaseline = max(afterBaseline, p.height - pos)
                    }
                }
                if (!hasNonDivider) {
                    for (i in 0 until n) {
                        if (placeables[i] != null) continue
                        val p = measurables[i].measure(
                            Constraints(minWidth = 0, maxWidth = dividerMaxW[i].coerceAtLeast(0), minHeight = 0, maxHeight = childMaxH),
                        )
                        placeables[i] = p
                        maxChildH = max(maxChildH, p.height)
                    }
                }
                val contentH = max(maxChildH, beforeBaseline + afterBaseline)
                val rowH = contentH.coerceIn(constraints.minHeight, constraints.maxHeight)
                if (hasNonDivider) {
                    for (i in 0 until n) {
                        if (placeables[i] != null) continue
                        placeables[i] = measurables[i].measure(
                            Constraints(minWidth = 0, maxWidth = dividerMaxW[i].coerceAtLeast(0), minHeight = rowH, maxHeight = rowH),
                        )
                    }
                }
                var widthSum = 0L
                for (i in 0 until n) {
                    widthSum += placeables[i]!!.width
                }
                val contentW = (widthSum + totalGap).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                val rowW = contentW.coerceIn(constraints.minWidth, constraints.maxWidth)
                return layout(rowW, rowH) {
                    var x = 0
                    for (i in 0 until n) {
                        val p = placeables[i]!!
                        val d = data[i]
                        val pos = d?.linePosition(p) ?: AlignmentLine.Unspecified
                        val y = if (pos != AlignmentLine.Unspecified) {
                            beforeBaseline - pos
                        } else {
                            (d?.align ?: verticalAlignment).align(p.height, rowH)
                        }
                        p.placeRelative(x, y)
                        if (i < n - 1) x += p.width + gapPx
                    }
                }
            }

            private fun IntrinsicMeasureScope.intrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
                maxWidth: Boolean,
            ): Int {
                val n = measurables.size
                if (n == 0) return 0
                val gapPx = gap.roundToPx()
                val totalGap = (gapPx.toLong() * (n - 1)).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                val hasSpacer = measurables.any { (it.parentData as? BernRowData)?.spacer == true }
                var fixed = 0L
                var kept = 0L
                var totalWeight = 0f
                var maxUnit = 0f
                for (m in measurables) {
                    val d = m.parentData as? BernRowData
                    val w = d?.weight ?: 0f
                    val childW = m.bernIntrinsicWidth(maxWidth, height)
                    if (w <= 0f) {
                        fixed += childW
                    } else {
                        totalWeight += w
                        if (hasSpacer && d?.keeps == true) {
                            kept += childW
                        } else {
                            maxUnit = max(maxUnit, childW / w)
                        }
                    }
                }
                val weighted = kept + (maxUnit * totalWeight).roundToInt().toLong()
                return (fixed + weighted + totalGap).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
            }

            private fun IntrinsicMeasureScope.intrinsicHeight(
                measurables: List<IntrinsicMeasurable>,
                width: Int,
                maxHeight: Boolean,
            ): Int {
                val n = measurables.size
                if (n == 0) return 0
                if (width == Constraints.Infinity) {
                    val nonDividers = measurables.filter { (it.parentData as? BernRowData)?.divider != true }
                    val pool = if (nonDividers.isNotEmpty()) nonDividers else measurables
                    return pool.maxOf { it.bernIntrinsicHeight(maxHeight, Constraints.Infinity) }
                }
                val gapPx = gap.roundToPx()
                val totalGap = (gapPx.toLong() * (n - 1)).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                val room = (width - totalGap).coerceAtLeast(0)
                val data = Array(n) { measurables[it].parentData as? BernRowData }
                val ideal = IntArray(n) { i ->
                    if ((data[i]?.weight ?: 0f) <= 0f) measurables[i].bernIntrinsicWidth(max = true, Constraints.Infinity) else 0
                }
                var unweightedIdeal = 0L
                for (i in 0 until n) if ((data[i]?.weight ?: 0f) <= 0f) unweightedIdeal += ideal[i]
                val offered = if (unweightedIdeal > room.toLong()) bernOfferUnweighted(n, data, ideal, room) else null
                var fixedUsed = 0
                val weighted = ArrayList<Int>(n)
                val childWidths = IntArray(n)
                for (i in 0 until n) {
                    if ((data[i]?.weight ?: 0f) <= 0f) {
                        if (offered != null) {
                            childWidths[i] = offered[i]
                            fixedUsed += offered[i]
                        } else {
                            val otherIdeal = (unweightedIdeal - ideal[i]).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                            childWidths[i] = (room - otherIdeal).coerceIn(ideal[i], room)
                            fixedUsed += ideal[i]
                        }
                    } else {
                        weighted.add(i)
                    }
                }
                val free = (room - fixedUsed).coerceAtLeast(0)
                val hasSpacer = (0 until n).any { data[it]?.spacer == true }
                val caps = IntArray(n) { i ->
                    val maxW = data[i]?.maxWidth
                    if (maxW != null && maxW != Dp.Unspecified && maxW > 0.dp) maxW.roundToPx() else Int.MAX_VALUE
                }
                val kept = IntArray(n) { i ->
                    if (hasSpacer && caps[i] < Int.MAX_VALUE) caps[i]
                    else if (hasSpacer && data[i]?.keeps == true) measurables[i].bernIntrinsicWidth(max = true, Constraints.Infinity)
                    else 0
                }
                bernShareWeighted(weighted, data, kept, caps, free, childWidths)
                val hasNonDivider = (0 until n).any { data[it]?.divider != true }
                var tallest = 0
                for (i in 0 until n) {
                    if (hasNonDivider && data[i]?.divider == true) continue
                    tallest = max(tallest, measurables[i].bernIntrinsicHeight(maxHeight, childWidths[i]))
                }
                return tallest
            }

            override fun IntrinsicMeasureScope.minIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int = intrinsicWidth(measurables, height, maxWidth = false)

            override fun IntrinsicMeasureScope.maxIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int = intrinsicWidth(measurables, height, maxWidth = true)

            override fun IntrinsicMeasureScope.minIntrinsicHeight(
                measurables: List<IntrinsicMeasurable>,
                width: Int,
            ): Int = intrinsicHeight(measurables, width, maxHeight = false)

            override fun IntrinsicMeasureScope.maxIntrinsicHeight(
                measurables: List<IntrinsicMeasurable>,
                width: Int,
            ): Int = intrinsicHeight(measurables, width, maxHeight = true)
        }
    }
    Layout(
        content = {
            CompositionLocalProvider(LocalBernFlex provides null) {
                BernRowScopeInstance.content()
            }
        },
        modifier = modifier,
        measurePolicy = policy,
    )
}

// @bern:wear-skip-start
// MARK: - Modals

/// `Modal`: a Material dialog over the window, which dims what lies below
/// and takes no input there: a card of `width` × `height` (without a
/// height, as tall as its content), at least 16 points from the window's
/// edges, or with `cover` the whole window where
/// it is compact. The element's `appear` and `disappear` play on the card;
/// inside an animated branch the branch's clock drives them, so the card
/// leaves with its transition before the dialog closes.
@OptIn(androidx.compose.animation.ExperimentalSharedTransitionApi::class)
@Composable
fun BernModal(
    width: Dp,
    height: Dp,
    cover: Boolean,
    enter: EnterTransition?,
    exit: ExitTransition?,
    dismiss: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    if (!LocalBernPageVisible.current) return
    val window = LocalBernWindow.current
    val covering = cover && window.compact
    val visibility = LocalBernVisibility.current
    val dark = bernDark()
    Dialog(
        onDismissRequest = { dismiss?.invoke() },
        properties = DialogProperties(
            dismissOnBackPress = dismiss != null,
            dismissOnClickOutside = dismiss != null,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        val view = LocalView.current
        SideEffect {
            (view.parent as? DialogWindowProvider)?.window?.let { dialogWindow ->
                dialogWindow.setDimAmount(0.24f)
                dialogWindow.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
                // A modal has its own Window; the activity's system-bar
                // appearance does not carry into an edge-to-edge dialog.
                val controller = androidx.core.view.WindowCompat.getInsetsController(dialogWindow, view)
                controller.isAppearanceLightStatusBars = !dark
                controller.isAppearanceLightNavigationBars = !dark
            }
        }
        // Measure the card in the space above the keyboard, so scrollable
        // fields can shrink while the dialog's footer remains reachable.
        val dismissBg = if (dismiss != null && !covering) {
            Modifier.clickable(
                indication = null,
                interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
            ) { dismiss() }
        } else {
            Modifier
        }
        val viewport = Modifier.fillMaxSize().then(dismissBg).imePadding()
            .then(if (covering) Modifier else Modifier.safeDrawingPadding())
        BoxWithConstraints(viewport, contentAlignment = Alignment.Center) {
            val card = if (covering) {
                Modifier.fillMaxSize()
            } else {
                val cardWidth = min(width.value, maxWidth.value - 32f).coerceAtLeast(0f).dp
                val most = (maxHeight.value - 32f).coerceAtLeast(0f)
                if (height == Dp.Unspecified) Modifier.width(cardWidth).bernFitHeight(most.dp)
                else Modifier.size(cardWidth, min(height.value, most).dp)
            }
            val blockOutside = if (dismiss != null && !covering) {
                Modifier.clickable(
                    indication = null,
                    interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                ) {}
            } else {
                Modifier
            }
            val surface: @Composable (Modifier) -> Unit = { modifier ->
                Surface(
                    modifier = modifier.then(blockOutside),
                    shape = if (covering) RectangleShape else AlertDialogDefaults.shape,
                    color = AlertDialogDefaults.containerColor,
                    tonalElevation = AlertDialogDefaults.TonalElevation,
                    shadowElevation = if (covering) 0.dp else 8.dp,
                ) {
                    BernPopupContent(if (covering) WindowInsets.systemBars.asPaddingValues() else PaddingValues()) {
                        content()
                    }
                }
            }
            if (visibility != null) {
                val moving = with(visibility) {
                    Modifier.animateEnterExit(enter = enter ?: EnterTransition.None, exit = exit ?: ExitTransition.None)
                }
                surface(card.then(moving))
            } else {
                val state = remember { MutableTransitionState(enter == null).apply { targetState = true } }
                AnimatedVisibility(visibleState = state, enter = enter ?: EnterTransition.None) { surface(card) }
            }
        }
    }
}

/// A modal card without a height: as tall as its content at its width
/// (a scroll view as tall as what it scrolls, a spacer nothing), at most
/// `most`. Content that cannot say its height before it is measured, such
/// as a lazy list, takes `most`.
private fun Modifier.bernFitHeight(most: Dp) = layout { measurable, constraints ->
    val room = constraints.constrainHeight(most.roundToPx())
    val natural = try {
        measurable.maxIntrinsicHeight(constraints.maxWidth)
    } catch (_: IllegalStateException) {
        room
    }
    val height = natural.coerceIn(constraints.minHeight, room)
    val placeable = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}

// @bern:wear-skip-end

// MARK: - Timers

/// `Timer`: runs `action` every `interval` seconds (at least 0.05) while
/// composed and enabled; turning it off or leaving cancels the next one.
@Composable
fun BernTimer(interval: Double, enabled: Boolean, action: () -> Unit) {
    val current by rememberUpdatedState(action)
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(enabled, interval, pageVisible) {
        if (!enabled || !pageVisible) return@LaunchedEffect
        val millis = (max(0.05, interval) * 1000).toLong()
        while (true) {
            delay(millis)
            current()
        }
    }
}

// MARK: - Watch

/// `Watch`: runs its action when composed and whenever `value` changes.
@Composable
fun BernWatch(value: Any?, action: () -> Unit) {
    val current by rememberUpdatedState(action)
    LaunchedEffect(value) { current() }
}

// @bern:wear-skip-start
// MARK: - Control groups

/// `ControlGroup`: related controls on one capsule of the tonal surface,
/// 40 points tall unless `height` says, named by `label`.
@Composable
fun BernControlGroup(label: String?, height: Dp?, content: @Composable RowScope.() -> Unit) {
    Surface(
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        modifier = Modifier.height(height ?: 40.dp).semantics { if (label != null) contentDescription = label },
    ) {
        Row(
            Modifier.padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            content = content,
        )
    }
}

// @bern:wear-skip-end

// MARK: - Forms

/// The rows of a form's sections: their least height and their insets
/// across and along, from `Form` or `Section`.
class BernRows(val height: Dp?, val x: Dp?, val y: Dp?)

val LocalBernFormRows = staticCompositionLocalOf<BernRows?> { null }

/// Whether a view stands in a section's rows, which give it its height and
/// insets: a row there adds no room of its own.
val LocalBernInRows = staticCompositionLocalOf { false }

/// The top edge of a plain section. A form's sections pass it up, so the
/// form sees whether one stands at the top of its rows, wherever it came
/// from: a slot, a component, a condition.
private val BernHeadingTop = HorizontalAlignmentLine(::min)

/// A scrolling form: its sections `gap` apart (20 unless given). One
/// opening with a plain section starts at the top of its page.
// @bern:wear-skip-start
@Composable
fun BernForm(gap: Dp?, rows: BernRows, content: @Composable ColumnScope.() -> Unit) {
    // It keeps no room around its rows: a canvas that bleeds in it reaches
    // past the sides alone.
    val room = remember { BernScrollRoom() }
    CompositionLocalProvider(LocalBernFormRows provides rows, LocalBernScrollRoom provides room) {
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, bottom = 16.dp)
                .bernFormTop(16.dp),
            verticalArrangement = Arrangement.spacedBy(gap ?: 20.dp),
            content = content,
        )
    }
}

// @bern:wear-skip-end

/// Room `top` above a form's rows, unless a plain section opens them. The
/// form keeps at least the height it is asked for: a smaller one would be
/// centered in it, moving the rows down.
private fun Modifier.bernFormTop(top: Dp) = layout { measurable, constraints ->
    val room = top.roundToPx()
    val rows = measurable.measure(constraints.offset(vertical = -room))
    val above = if (rows[BernHeadingTop] == 0) 0 else room
    layout(constraints.constrainWidth(rows.width), constraints.constrainHeight(rows.height + above)) {
        rows.place(0, above)
    }
}

/// A section of a form: its title, its rows and its footer. With row
/// metrics (its own `padding_x`, `padding_y`, or the form's, and the form's
/// `row_height`), each child is a row inset by them and at least that
/// tall, its content centered along; without, the children stand 8 apart.
/// A plain section is a heading on the page, as Material's sections are:
/// its rows keep the page's layout, whatever the form gives its groups,
/// only its own insets apply, and they stand without room between them.
@androidx.compose.ui.UiComposable
@Composable
fun BernSection(
    title: String?,
    footer: String?,
    plain: Boolean = false,
    paddingX: Dp? = null,
    paddingY: Dp? = null,
    content: @Composable @androidx.compose.ui.UiComposable () -> Unit,
) {
    val form = LocalBernFormRows.current?.takeUnless { plain }
    val x = paddingX ?: form?.x
    val y = paddingY ?: form?.y
    val height = form?.height
    val heading = if (plain) Modifier.bernHeading() else Modifier
    Column(Modifier.fillMaxWidth().then(heading), verticalArrangement = Arrangement.spacedBy(if (plain) 0.dp else 8.dp)) {
        if (title != null) {
            Text(title, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
        }
        if (!plain && x == null && y == null && height == null) {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }
        } else {
            CompositionLocalProvider(LocalBernInRows provides true) {
                BernRowsLayout(height, x ?: 0.dp, y ?: 0.dp, content)
            }
        }
        if (footer != null) {
            Text(footer, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/// Marks a plain section's top edge for the form around it.
private fun Modifier.bernHeading() = layout { measurable, constraints ->
    val section = measurable.measure(constraints)
    layout(section.width, section.height, mapOf(BernHeadingTop to 0)) { section.place(0, 0) }
}

/// Each child a row the full width: inset `x` across and `y` along, at
/// least `height` tall, its content centered along.
@Composable
private fun BernRowsLayout(height: Dp?, x: Dp, y: Dp, content: @Composable () -> Unit) {
    Layout(content, Modifier.fillMaxWidth()) { measurables, constraints ->
        val inX = x.roundToPx()
        val inY = y.roundToPx()
        val least = height?.roundToPx() ?: 0
        val width = constraints.maxWidth
        val inner = max(0, width - 2 * inX)
        val placeables = measurables.map { it.measure(Constraints(minWidth = 0, maxWidth = inner)) }
        val rows = placeables.map { max(least, it.height + 2 * inY) }
        layout(width, rows.sum()) {
            var top = 0
            placeables.forEachIndexed { index, placeable ->
                placeable.place(inX, top + (rows[index] - placeable.height) / 2)
                top += rows[index]
            }
        }
    }
}

// MARK: - Search palette

/// One result a palette moves to with the arrow keys: where it is on
/// screen and what choosing it does.
class BernPaletteEntry(var top: Float, var activate: () -> Unit)

/// An open palette: its results in screen order, the one the keys stand
/// at, and how it closes.
class BernPaletteState(val dismiss: () -> Unit) {
    val entries = mutableStateMapOf<Any, BernPaletteEntry>()
    var current by mutableStateOf<Any?>(null)

    private fun ordered(): List<Any> = entries.entries.sortedBy { it.value.top }.map { it.key }

    fun move(step: Int) {
        val order = ordered()
        if (order.isEmpty()) return
        val at = order.indexOf(current)
        current = when {
            at < 0 -> if (step > 0) order.first() else order.last()
            else -> order[(at + step).coerceIn(0, order.size - 1)]
        }
    }

    /// Chooses the current result; false when there is none.
    fun choose(): Boolean {
        val entry = current?.let { entries[it] } ?: return false
        entry.activate()
        return true
    }
}

val LocalBernSearchPalette = compositionLocalOf<BernPaletteState?> { null }

/// The palettes on screen by target, so a shortcut opens one.
object BernSearchPalettes {
    private val openers = HashMap<String, () -> Unit>()

    fun register(target: String, open: () -> Unit) {
        openers[target] = open
    }

    fun remove(target: String, open: () -> Unit) {
        if (openers[target] === open) openers.remove(target)
    }

    fun open(target: String) {
        openers[target]?.invoke()
    }
}

// @bern:wear-skip-start
/// `Search(style: palette)`: a search button that opens the search over
/// the window, a Material dialog: the field and a way to close it on top,
/// the results below, built only while it is open. A compact window shows
/// it full screen, a wider one as a card of `width` × `height`. The arrow
/// keys move among the results, Return chooses the current one or else
/// submits, Escape or the system back closes it. External entries open it
/// with `activate` or `focus`.
@Composable
fun BernSearchPalette(
    target: String,
    text: String,
    onText: (String) -> Unit,
    prompt: String,
    panelPrompt: String,
    width: Dp,
    height: Dp,
    submit: (() -> Unit)?,
    results: @Composable ColumnScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) open = false }
    val opener = remember { { open = true } }
    DisposableEffect(target, opener, pageVisible) {
        if (pageVisible) BernSearchPalettes.register(target, opener)
        onDispose { BernSearchPalettes.remove(target, opener) }
    }
    BernControl(
        target, "search", prompt,
        actions = BernControlActions(
            activate = opener, edit = onText, submit = submit, value = { if (open) "open: $text" else text }, focus = opener,
        ),
    )
    IconButton(onClick = opener, modifier = Modifier.testTag(target)) {
        Icon(Icons.Filled.Search, contentDescription = prompt)
    }
    if (!open || !pageVisible) return
    if (!LocalBernPageVisible.current) return
    val window = LocalBernWindow.current
    val compact = window.compact
    Dialog(
        onDismissRequest = { open = false },
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = !compact),
    ) {
        val state = remember { BernPaletteState { open = false } }
        val focus = remember { FocusRequester() }
        BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = if (compact) Alignment.TopCenter else Alignment.Center) {
            val card = if (compact) {
                Modifier.fillMaxSize()
            } else {
                Modifier.size(min(width.value, maxWidth.value - 32f).coerceAtLeast(0f).dp, min(height.value, maxHeight.value - 32f).coerceAtLeast(0f).dp)
            }
            Surface(
                modifier = card.onPreviewKeyEvent { event ->
                    if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                    when (event.key) {
                        Key.DirectionDown -> { state.move(1); true }
                        Key.DirectionUp -> { state.move(-1); true }
                        Key.Enter, Key.NumPadEnter -> {
                            if (!state.choose()) submit?.invoke()
                            true
                        }
                        Key.Escape -> { open = false; true }
                        else -> false
                    }
                },
                shape = if (compact) RectangleShape else AlertDialogDefaults.shape,
                color = AlertDialogDefaults.containerColor,
                tonalElevation = AlertDialogDefaults.TonalElevation,
                shadowElevation = if (compact) 0.dp else 8.dp,
            ) {
                BernPopupContent(if (compact) WindowInsets.systemBars.asPaddingValues() else PaddingValues()) {
                  CompositionLocalProvider(LocalBernSearchPalette provides state) {
                    Column(Modifier.fillMaxSize()) {
                        Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            TextField(
                                value = text,
                                onValueChange = onText,
                                placeholder = { Text(panelPrompt) },
                                leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                                keyboardActions = KeyboardActions(onSearch = { if (!state.choose()) submit?.invoke() }),
                                colors = TextFieldDefaults.colors(
                                    focusedIndicatorColor = Color.Transparent,
                                    unfocusedIndicatorColor = Color.Transparent,
                                ),
                                shape = CircleShape,
                                modifier = Modifier.weight(1f).focusRequester(focus),
                            )
                            IconButton(onClick = { open = false }) {
                                Icon(Icons.Filled.Close, contentDescription = BernText.string("bern.window.done"))
                            }
                        }
                        HorizontalDivider()
                        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = 4.dp), content = results)
                    }
                  }
                }
            }
        }
        LaunchedEffect(Unit) { focus.requestFocus() }
    }
}

/// `SearchItem`: a result row with its icon, label, detail and hint, or
/// the content given instead. Choosing it closes the palette it stands in
/// and then runs its action, for the user and for external entries alike;
/// with `navigation` the arrow keys stop at it, and the one they stand at
/// is highlighted.
@Composable
fun BernSearchItem(
    target: String,
    label: String,
    icon: ImageVector?,
    detail: String?,
    hint: String?,
    navigation: Boolean,
    actions: BernControlActions,
    content: (@Composable () -> Unit)? = null,
) {
    val palette = LocalBernSearchPalette.current
    val choose: () -> Unit = {
        palette?.dismiss()
        actions.activate?.invoke()
    }
    BernControl(
        target, "button", label,
        actions = BernControlActions(
            activate = choose,
            value = actions.value,
            setFile = actions.setFile?.let { set -> { url: String -> palette?.dismiss(); set(url) } },
            fileKinds = actions.fileKinds,
        ),
    )
    val token = remember { Any() }
    val entry = remember { BernPaletteEntry(0f, choose) }
    entry.activate = choose
    if (palette != null && navigation) {
        DisposableEffect(palette, token) {
            palette.entries[token] = entry
            onDispose {
                palette.entries.remove(token)
                if (palette.current == token) palette.current = null
            }
        }
    }
    val current = palette != null && palette.current == token
    val row = Modifier
        .fillMaxWidth()
        .testTag(target)
        .onGloballyPositioned { entry.top = it.positionInRoot().y }
        .pointerInput(palette, navigation) {
            if (palette == null || !navigation) return@pointerInput
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent()
                    if (event.type == PointerEventType.Enter || event.type == PointerEventType.Move) palette.current = token
                }
            }
        }
        .clickable(onClick = choose)
    if (content != null) {
        Box(
            row
                .background(if (current) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                .padding(horizontal = 16.dp, vertical = 8.dp),
        ) { content() }
        return
    }
    ListItem(
        headlineContent = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = detail?.let { { Text(it, maxLines = 1, overflow = TextOverflow.Ellipsis) } },
        leadingContent = icon?.let { { Icon(it, contentDescription = null) } },
        trailingContent = hint?.let { { Text(it, style = MaterialTheme.typography.labelMedium) } },
        colors = ListItemDefaults.colors(
            containerColor = if (current) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent,
        ),
        modifier = row,
    )
}

// @bern:wear-skip-end

// @bern:wear-skip-start
// MARK: - Search fields of a set size

/// The search field standing in a page at its own `height` and text
/// `fontSize`: Material's search field shape, a capsule of the tonal
/// surface with the search icon, the prompt while empty and a way to clear
/// it.
@Composable
fun BernSizedSearchField(
    value: String,
    onChange: (String) -> Unit,
    prompt: String,
    submit: (() -> Unit)?,
    modifier: Modifier,
    width: Dp?,
    height: Dp?,
    fontSize: Float?,
    autoFocus: Boolean = false,
) {
    val style = MaterialTheme.typography.bodyLarge.let { base ->
        if (fontSize != null) base.copy(fontSize = fontSize.sp, lineHeight = TextUnit.Unspecified) else base
    }.copy(color = MaterialTheme.colorScheme.onSurface)
    val iconSize = bernIconSize((fontSize ?: 16f) * 1.1f)
    Surface(
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        modifier = modifier
            .then(if (width != null) Modifier.width(width) else Modifier.fillMaxWidth())
            .height(height ?: 56.dp),
    ) {
        Row(Modifier.padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Filled.Search, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(iconSize))
            Spacer(Modifier.width(6.dp))
            BasicTextField(
                value = value,
                onValueChange = onChange,
                singleLine = true,
                textStyle = style,
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { submit?.invoke() }),
                modifier = Modifier.bernEditingFocus().then(bernAutoFocus(autoFocus)).weight(1f).semantics { contentDescription = prompt },
                decorationBox = { field ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (value.isEmpty()) Text(prompt, style = style, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                        field()
                    }
                },
            )
            if (value.isNotEmpty()) {
                Icon(
                    Icons.Filled.Close,
                    contentDescription = BernText.string("bern.window.done"),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(iconSize).clip(CircleShape).clickable { onChange("") },
                )
            }
        }
    }
}

// @bern:wear-skip-end
