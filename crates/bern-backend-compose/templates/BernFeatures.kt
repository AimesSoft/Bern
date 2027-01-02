// Bern Compose features. Generated build input; do not edit.
//
// What media applications need beyond the standard components: the theme
// chosen at run time, parts fixed to one appearance, keyboard shortcuts,
// lengths that follow state, panels, notices, files, scrolling that rests
// on items, gestures bound to values, rails and popover buttons.

@file:androidx.compose.ui.UiComposable

package dev.bern.runtime

import android.content.Context
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.DecayAnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.calculateTargetValue
import androidx.compose.animation.rememberSplineBasedDecay
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.FlingBehavior
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.ui.platform.LocalViewConfiguration
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.drop
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.compose.currentStateAsState
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.SubcomposeLayoutState
import androidx.compose.ui.layout.SubcomposeSlotReusePolicy
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.toSize
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.offset
import androidx.compose.runtime.derivedStateOf
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.statusBars
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import kotlinx.coroutines.flow.first
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.viewinterop.AndroidView
import java.io.File
import java.nio.ByteBuffer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import android.util.LruCache
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.layout.onSizeChanged
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.FilledTonalIconToggleButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.ripple
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import kotlinx.coroutines.delay
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.TextButton
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import kotlin.math.abs
import kotlin.math.roundToInt
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp

// MARK: - Theme

/// The accent, appearance, dynamic color toggle, and default font family the
/// application chose at run time (`WindowSet(accent:, appearance:, dynamic_color:, font_family:)`);
/// unset, the system's.
@Stable
object BernThemeState {
    var accent by mutableStateOf<BernColor?>(null)
    var brandAccent by mutableStateOf<BernColor?>(null)
    var appearance by mutableStateOf<String?>(null)
    var fontFamily by mutableStateOf("")
    var dynamicColor by mutableStateOf<Boolean?>(null)
}

/// Active window-wide font family name (`""` when using the platform default).
val LocalBernFontFamily = compositionLocalOf { "" }

/// Runtime semantic palette (`WindowSet(palette:)`), parsed from a JSON object
/// mapping semantic roles to `{ "light": "#RRGGBB", "dark": "#RRGGBB" }`.
/// Reading `roles` inside a Composable subscribes it to live updates.
@Stable
object BernRuntimePalette {
    var roles by mutableStateOf<Map<String, BernColor.Fixed>>(emptyMap())
        private set

    private var raw: String = ""

    fun update(json: String) {
        if (json == raw) return
        raw = json
        roles = parse(json)
    }

    fun parse(text: String): Map<String, BernColor.Fixed> {
        if (text.isBlank()) return emptyMap()
        return try {
            val root = org.json.JSONObject(text)
            val out = LinkedHashMap<String, BernColor.Fixed>()
            val keys = root.keys()
            while (keys.hasNext()) {
                val role = keys.next()
                val pair = root.optJSONObject(role) ?: continue
                val light = hex(pair.optString("light", "")) ?: continue
                val dark = hex(pair.optString("dark", "")) ?: continue
                out[role] = BernColor.Fixed(light, dark)
            }
            out
        } catch (_: Throwable) {
            emptyMap()
        }
    }

    private fun hex(value: String): Long? {
        if (value.length != 7 || value[0] != '#') return null
        return value.substring(1).toLongOrNull(16)
    }
}

/// Whether what is drawn here is dark: a part fixed to one appearance,
/// the application's choice, or the system's.
val LocalBernDark = compositionLocalOf<Boolean?> { null }

@Composable
fun bernDark(): Boolean = LocalBernDark.current ?: isSystemInDarkTheme()

// @bern:wear-skip-start
/// Material colors for `dark`, with complete containers for a fixed accent
/// and any active runtime semantic palette overrides.
@Composable
fun BernScheme(dark: Boolean, content: @Composable () -> Unit) {
    val paletteRoles = BernRuntimePalette.roles
    val dynamicColor = BernThemeState.dynamicColor
    val useDynamic = dynamicColor != false
    val effectiveAccent = paletteRoles["accent"]
        ?: BernThemeState.accent
        ?: if (dynamicColor == false) BernThemeState.brandAccent else null
    val base = BernSchemes.get(
        LocalContext.current,
        androidx.compose.ui.platform.LocalConfiguration.current,
        dark,
        effectiveAccent,
        useDynamic,
    )
    val colors = remember(base, dark, paletteRoles) {
        if (paletteRoles.isEmpty()) base else bernApplyPaletteScheme(base, dark, paletteRoles)
    }
    val globalFontName = BernThemeState.fontFamily.trim()
    val globalFont = remember(globalFontName, BernFontRegistry.version) {
        bernResolveFontFamily(globalFontName)
    }
    CompositionLocalProvider(
        LocalBernDark provides dark,
        LocalBernFontFamily provides globalFontName,
    ) {
        MaterialTheme(colorScheme = colors) {
            val baseTextStyle = LocalTextStyle.current.copy(
                localeList = androidx.compose.ui.text.intl.LocaleList(BernLanguage.current),
            )
            val styledTextStyle = if (globalFont != null) {
                baseTextStyle.copy(fontFamily = globalFont)
            } else {
                baseTextStyle
            }
            CompositionLocalProvider(
                LocalTextStyle provides styledTextStyle,
                content = content,
            )
        }
    }
}

internal fun bernApplyPaletteScheme(
    base: androidx.compose.material3.ColorScheme,
    dark: Boolean,
    roles: Map<String, BernColor.Fixed>,
): androidx.compose.material3.ColorScheme {
    fun pick(role: String): Color? = roles[role]?.let { Color(0xFF000000 or if (dark) it.dark else it.light) }
    val canvas = pick("surface.canvas")
    val textPrimary = pick("text.primary")
    return base.copy(
        primary = pick("accent") ?: base.primary,
        onPrimary = pick("on_accent") ?: base.onPrimary,
        background = canvas ?: base.background,
        surface = canvas ?: base.surface,
        onBackground = textPrimary ?: base.onBackground,
        onSurface = textPrimary ?: base.onSurface,
        onSurfaceVariant = pick("text.secondary") ?: base.onSurfaceVariant,
        surfaceContainer = pick("surface.panel") ?: base.surfaceContainer,
        surfaceContainerHigh = pick("surface.raised") ?: base.surfaceContainerHigh,
        outlineVariant = pick("control.border") ?: base.outlineVariant,
        error = pick("status.error") ?: base.error,
        onError = pick("on_error") ?: base.onError,
        secondaryContainer = pick("selection.background") ?: base.secondaryContainer,
        onSecondaryContainer = pick("selection.foreground") ?: base.onSecondaryContainer,
    )
}

/// The schemes made for the current configuration, by appearance and
/// accent: every part drawn in one appearance shares one, and they are
/// made again when the configuration (and with it the wallpaper's colors)
/// changes.
private object BernSchemes {
    private data class Key(val dark: Boolean, val accent: BernColor?, val dynamicColor: Boolean)

    private var configuration: android.content.res.Configuration? = null
    private val made = HashMap<Key, androidx.compose.material3.ColorScheme>()

    fun get(
        context: Context,
        configuration: android.content.res.Configuration,
        dark: Boolean,
        accent: BernColor?,
        dynamicColor: Boolean = true,
    ): androidx.compose.material3.ColorScheme {
        if (configuration != this.configuration) {
            made.clear()
            this.configuration = android.content.res.Configuration(configuration)
        }
        return made.getOrPut(Key(dark, accent, dynamicColor)) {
            val colors = if (dynamicColor && Build.VERSION.SDK_INT >= 31) {
                if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            } else {
                if (dark) darkColorScheme() else lightColorScheme()
            }
            if (accent != null) {
                val color = BernPalette(colors, dark).color(accent)
                val fixed = BernPalette(lightColorScheme(), false).color(accent)
                bernAccentScheme(color, fixed, dark)
            } else colors
        }
    }
}

/// A chosen accent must not inherit unrelated hues from the wallpaper.
/// Keep surfaces neutral and derive all accent containers from the choice.
/// Channel-wise mixing also keeps a grayscale input exactly grayscale.
internal fun bernAccentScheme(color: Color, fixed: Color, dark: Boolean): androidx.compose.material3.ColorScheme {
    fun neutral(light: Long, night: Long) = Color(0xFF000000 or if (dark) night else light)
    fun mix(base: Color, tint: Color, amount: Float) = Color(
        red = base.red + (tint.red - base.red) * amount,
        green = base.green + (tint.green - base.green) * amount,
        blue = base.blue + (tint.blue - base.blue) * amount,
    )
    fun on(fill: Color) = if (fill.luminance() > 0.179f) Color.Black else Color.White
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val canvas = neutral(0xFAFAFA, 0x121212)
    val text = neutral(0x1B1B1B, 0xE2E2E2)
    val muted = neutral(0x494949, 0xC7C7C7)
    val container = mix(canvas, color, if (dark) 0.22f else 0.14f)
    val secondary = mix(color, text, 0.25f)
    val secondaryContainer = mix(canvas, color, if (dark) 0.16f else 0.10f)
    val tertiary = mix(color, text, 0.45f)
    val tertiaryContainer = mix(canvas, color, if (dark) 0.12f else 0.08f)
    val fixedContainer = mix(Color.White, fixed, 0.15f)
    val fixedDim = mix(Color.White, fixed, 0.28f)
    val monochrome = color.red == color.green && color.green == color.blue
    return base.copy(
        primary = color, onPrimary = on(color),
        primaryContainer = container, onPrimaryContainer = text,
        inversePrimary = if (dark) mix(Color.Black, fixed, 0.85f) else mix(Color.White, color, 0.45f),
        secondary = secondary, onSecondary = on(secondary),
        secondaryContainer = secondaryContainer, onSecondaryContainer = text,
        tertiary = tertiary, onTertiary = on(tertiary),
        tertiaryContainer = tertiaryContainer, onTertiaryContainer = text,
        background = canvas, onBackground = text,
        surface = canvas, onSurface = text,
        surfaceVariant = neutral(0xE3E3E3, 0x444444), onSurfaceVariant = muted,
        surfaceTint = color,
        inverseSurface = neutral(0x303030, 0xE2E2E2), inverseOnSurface = neutral(0xF1F1F1, 0x303030),
        error = if (monochrome) color else base.error,
        onError = if (monochrome) on(color) else base.onError,
        errorContainer = if (monochrome) container else base.errorContainer,
        onErrorContainer = if (monochrome) text else base.onErrorContainer,
        outline = neutral(0x777777, 0x929292), outlineVariant = neutral(0xC7C7C7, 0x444444),
        scrim = Color.Black,
        surfaceBright = neutral(0xFAFAFA, 0x383838), surfaceDim = neutral(0xDADADA, 0x121212),
        surfaceContainerLowest = neutral(0xFFFFFF, 0x0D0D0D),
        surfaceContainerLow = neutral(0xF5F5F5, 0x1A1A1A),
        surfaceContainer = neutral(0xEFEFEF, 0x1F1F1F),
        surfaceContainerHigh = neutral(0xE9E9E9, 0x292929),
        surfaceContainerHighest = neutral(0xE2E2E2, 0x343434),
        primaryFixed = fixedContainer, primaryFixedDim = fixedDim,
        onPrimaryFixed = Color.Black, onPrimaryFixedVariant = Color(0xFF333333),
        secondaryFixed = fixedContainer, secondaryFixedDim = fixedDim,
        onSecondaryFixed = Color.Black, onSecondaryFixedVariant = Color(0xFF333333),
        tertiaryFixed = fixedContainer, tertiaryFixedDim = fixedDim,
        onTertiaryFixed = Color.Black, onTertiaryFixedVariant = Color(0xFF333333),
    )
}

// @bern:wear-skip-end

/// Content always drawn light or dark (`appearance:`), whatever the
/// window's appearance; what opens from it follows it.
@Composable
fun BernAppearance(dark: Boolean, content: @Composable () -> Unit) {
    BernScheme(dark) {
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurface, content = content)
    }
}

/// A local control tint, inherited by popup content as well as inline controls.
@Composable
fun BernTint(role: String, content: @Composable () -> Unit) {
    val tint = bernPalette().role(role)
    val foreground = if (tint.red + tint.green + tint.blue > 1.5f) Color.Black else Color.White
    MaterialTheme(colorScheme = MaterialTheme.colorScheme.copy(
        primary = tint, onPrimary = foreground,
        secondary = tint, onSecondary = foreground,
        secondaryContainer = tint, onSecondaryContainer = foreground,
        tertiary = tint, onTertiary = foreground,
    )) {
        CompositionLocalProvider(
            LocalTextStyle provides LocalTextStyle.current.copy(
                localeList = androidx.compose.ui.text.intl.LocaleList(BernLanguage.current),
            ),
            content = content,
        )
    }
}

/// The `WindowSet`'s accent, appearance, runtime palette, dynamic color toggle
/// and font family, applied to every window.
@Composable
fun BernThemeChoice(
    accent: BernColor?,
    appearance: String?,
    palette: String = "",
    fontFamily: String = "",
    dynamicColor: Boolean? = null,
    brandAccent: BernColor? = null,
) {
    SideEffect {
        BernThemeState.accent = accent
        BernThemeState.brandAccent = brandAccent
        BernThemeState.appearance = appearance
        BernRuntimePalette.update(palette)
        BernThemeState.fontFamily = fontFamily
        BernThemeState.dynamicColor = dynamicColor
    }
}

// MARK: - Shortcuts

/// Keyboard shortcuts of the controls on screen: `cmd` is Control here,
/// the primary modifier off Apple systems. On a television the remote's
/// Back stands for `escape` and its Play/Pause for `space`, as on tvOS.
object BernShortcuts {
    private class Entry(
        val shortcut: String,
        val action: () -> Unit,
        val active: () -> Boolean,
        val quiet: Boolean = false,
        val hold: ((Boolean) -> Unit)? = null,
        val holdAfter: Double = 0.3,
    )

    private class ActiveHold(
        val token: Any,
        val keyCode: Int,
        val entry: Entry,
        var fired: Boolean = false,
        var timer: Runnable? = null,
    )

    private val entries = LinkedHashMap<Any, Entry>()
    private val mainHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private var activeHold: ActiveHold? = null

    /// Back pressed down that a shortcut took: its release is the
    /// shortcut's too, so the system does not go back as well.
    private var tookBack = false

    fun register(
        token: Any,
        shortcut: String,
        action: () -> Unit,
        active: () -> Boolean = { true },
        quiet: Boolean = false,
        hold: ((Boolean) -> Unit)? = null,
        holdAfter: Double = 0.3,
    ) {
        entries[token] = Entry(shortcut, action, active, quiet, hold, holdAfter)
    }

    fun remove(token: Any) {
        if (activeHold?.token === token) cancelHold()
        entries.remove(token)
    }

    fun cancelHold() {
        val current = activeHold ?: return
        activeHold = null
        current.timer?.let { mainHandler.removeCallbacks(it) }
        current.timer = null
        if (current.fired) {
            current.entry.hold?.invoke(false)
        }
    }

    /// Runs the action whose shortcut `event` presses; whether one did.
    /// Counts every non-quiet key pressed in the app, for `window.idle`.
    var keys by mutableLongStateOf(0L)
        private set

    private fun modifierName(code: Int): String? = when (code) {
        android.view.KeyEvent.KEYCODE_CTRL_LEFT,
        android.view.KeyEvent.KEYCODE_CTRL_RIGHT,
        android.view.KeyEvent.KEYCODE_META_LEFT,
        android.view.KeyEvent.KEYCODE_META_RIGHT -> "cmd"
        android.view.KeyEvent.KEYCODE_ALT_LEFT,
        android.view.KeyEvent.KEYCODE_ALT_RIGHT -> "alt"
        android.view.KeyEvent.KEYCODE_SHIFT_LEFT,
        android.view.KeyEvent.KEYCODE_SHIFT_RIGHT -> "shift"
        else -> null
    }

    private fun isQuietModifier(code: Int): Boolean {
        val mod = modifierName(code) ?: return false
        return entries.values.any { entry ->
            if (!entry.quiet || !entry.active()) return@any false
            val parts = entry.shortcut.replace("ctrl+", "cmd+").replace("cmd+cmd+", "cmd+").split("+")
            parts.size > 1 && mod in parts.dropLast(1)
        }
    }

    fun pressed(event: android.view.KeyEvent) {
        if (event.action == android.view.KeyEvent.ACTION_DOWN) {
            if (recorder == null && isQuietModifier(event.keyCode)) return
            keys += 1
        }
    }

    /// Whether `event` is an arrow of the keyboard or a remote's pad.
    fun isArrow(event: android.view.KeyEvent): Boolean =
        event.keyCode in android.view.KeyEvent.KEYCODE_DPAD_UP..android.view.KeyEvent.KEYCODE_DPAD_RIGHT

    /// The `ShortcutInput` waiting for a key: it takes every key meanwhile,
    /// and no shortcut runs. It hears the keys pressed with their
    /// modifiers, `""` to clear the shortcut, or null to leave it.
    var recorder: ((String?) -> Unit)? = null

    private var backTakenAt = 0L

    private val focusedEditors = mutableSetOf<Any>()

    fun editorFocused(token: Any, focused: Boolean) {
        if (focused) focusedEditors.add(token) else focusedEditors.remove(token)
    }

    /// Back ran a shortcut as a key a moment ago: the system tells of the
    /// same press again through its Back callback, which the engine's answer
    /// has not closed yet.
    fun justTookBack() = android.os.SystemClock.uptimeMillis() - backTakenAt < 500

    fun handle(event: KeyEvent, notifyIdle: Boolean = false): Boolean {
        val code = event.nativeKeyEvent.keyCode
        val back = code == android.view.KeyEvent.KEYCODE_BACK
        if (back && event.type == KeyEventType.KeyUp && tookBack) {
            tookBack = false
            return true
        }
        val held = activeHold
        if (held != null && code == held.keyCode) {
            if (event.type == KeyEventType.KeyUp) {
                activeHold = null
                held.timer?.let { mainHandler.removeCallbacks(it) }
                held.timer = null
                if (held.fired) {
                    held.entry.hold?.invoke(false)
                } else {
                    held.entry.action()
                }
                return true
            }
            if (event.type == KeyEventType.KeyDown && event.nativeKeyEvent.repeatCount > 0) {
                return true
            }
        }
        recorder?.let { record ->
            if (event.type == KeyEventType.KeyDown) {
                if (notifyIdle) keys += 1
                recorded(event, code)?.let { recordedKeys ->
                    recorder = null
                    if (back) tookBack = true
                    record(if (recordedKeys == "\u0000") null else recordedKeys)
                }
            }
            return true
        }
        if (event.type != KeyEventType.KeyDown) return false
        val remote = if (!BernHost.television) null else when (code) {
            android.view.KeyEvent.KEYCODE_BACK -> "escape"
            android.view.KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            android.view.KeyEvent.KEYCODE_MEDIA_PLAY,
            android.view.KeyEvent.KEYCODE_MEDIA_PAUSE -> "space"
            else -> null
        }
        val key = remote ?: keyName(code) ?: return false
        val plain = !event.isCtrlPressed && !event.isMetaPressed && !event.isAltPressed
        val plainEscape = plain && !event.isShiftPressed && key == "escape"
        val standardTextEdit = (event.isCtrlPressed || event.isMetaPressed) && !event.isAltPressed && !event.isShiftPressed &&
            (key == "x" || key == "c" || key == "v" || key == "a")
        if ((plain || standardTextEdit) && !plainEscape && focusedEditors.isNotEmpty()) return false
        val pressed = buildList {
            if (event.isCtrlPressed || event.isMetaPressed) add("cmd")
            if (event.isAltPressed) add("alt")
            if (event.isShiftPressed) add("shift")
            add(key)
        }.joinToString("+")
        // Of the shortcuts that take the keys now, the one composed last.
        val match = entries.entries.lastOrNull { (_, entry) ->
            entry.shortcut.replace("ctrl+", "cmd+").replace("cmd+cmd+", "cmd+") == pressed && entry.active()
        } ?: return false
        val entry = match.value
        val quiet = entry.quiet
        if (entry.hold != null) {
            if (event.nativeKeyEvent.repeatCount > 0) return true
            if (notifyIdle && !quiet) keys += 1
            cancelHold()
            val state = ActiveHold(match.key, code, entry)
            val delayMs = (entry.holdAfter * 1000.0).toLong().coerceAtLeast(1L)
            val task = Runnable {
                if (activeHold === state) {
                    state.fired = true
                    entry.hold.invoke(true)
                }
            }
            state.timer = task
            activeHold = state
            mainHandler.postDelayed(task, delayMs)
            return true
        }
        if (notifyIdle && !quiet) keys += 1
        if (back) {
            tookBack = true
            backTakenAt = android.os.SystemClock.uptimeMillis()
        }
        entry.action()
        return true
    }

    /// What a key pressed for a `ShortcutInput` gives: `"\u0000"` for
    /// Escape or Back, which leave the shortcut, `""` for Delete alone,
    /// which clears it, the keys with their modifiers, or null for a
    /// modifier alone and keys Bern has no name for, which it waits past.
    private fun recorded(event: KeyEvent, code: Int): String? {
        if (code == android.view.KeyEvent.KEYCODE_ESCAPE || code == android.view.KeyEvent.KEYCODE_BACK) return "\u0000"
        val key = keyName(code) ?: return null
        val held = buildList {
            if (event.isCtrlPressed || event.isMetaPressed) add("cmd")
            if (event.isAltPressed) add("alt")
            if (event.isShiftPressed) add("shift")
        }
        if (key == "delete" && held.isEmpty()) return ""
        return (held + key).joinToString("+")
    }

    /// A text in Bern's form, modifiers in order and the key in lower
    /// case; `""` for an empty text, null for one that is no shortcut.
    fun normalized(text: String): String? {
        val parts = text.split("+").map { it.trim().lowercase() }
        if (parts == listOf("")) return ""
        val key = parts.last()
        val modifiers = parts.dropLast(1)
        val order = listOf("cmd", "ctrl", "alt", "shift")
        if (!modifiers.all { it in order } || modifiers.toSet().size != modifiers.size) return null
        val printable = key.length == 1 && key[0].code in 33..126
        if (!printable && key !in NAMED) return null
        return (order.filter { it in modifiers } + key).joinToString("+")
    }

    private val NAMED = listOf(
        "space", "escape", "return", "tab", "delete", "up", "down", "left", "right", "home", "end",
        "pageup", "pagedown",
    )

    /// How Android writes a shortcut: `Ctrl+Shift+K`, `cmd` and `ctrl`
    /// both Ctrl; "" for none.
    fun display(text: String): String {
        val normal = normalized(text)?.takeIf { it.isNotEmpty() } ?: return ""
        val parts = normal.split("+")
        val key = parts.last()
        val words = mapOf(
            "escape" to "Esc", "return" to "Enter", "tab" to "Tab", "delete" to "Backspace",
            "up" to "↑", "down" to "↓", "left" to "←", "right" to "→", "home" to "Home", "end" to "End",
            "pageup" to "PgUp", "pagedown" to "PgDn",
        )
        val shown = if (key == "space") BernText.string("bern.shortcut.space") else words[key] ?: key.uppercase()
        return buildList {
            if ("cmd" in parts || "ctrl" in parts) add("Ctrl")
            if ("alt" in parts) add("Alt")
            if ("shift" in parts) add("Shift")
            add(shown)
        }.joinToString("+")
    }

    private fun keyName(code: Int): String? = when (code) {
        android.view.KeyEvent.KEYCODE_SPACE -> "space"
        android.view.KeyEvent.KEYCODE_ESCAPE -> "escape"
        android.view.KeyEvent.KEYCODE_ENTER -> "return"
        android.view.KeyEvent.KEYCODE_TAB -> "tab"
        android.view.KeyEvent.KEYCODE_DEL -> "delete"
        android.view.KeyEvent.KEYCODE_DPAD_UP -> "up"
        android.view.KeyEvent.KEYCODE_DPAD_DOWN -> "down"
        android.view.KeyEvent.KEYCODE_DPAD_LEFT -> "left"
        android.view.KeyEvent.KEYCODE_DPAD_RIGHT -> "right"
        android.view.KeyEvent.KEYCODE_MOVE_HOME -> "home"
        android.view.KeyEvent.KEYCODE_MOVE_END -> "end"
        android.view.KeyEvent.KEYCODE_PAGE_UP -> "pageup"
        android.view.KeyEvent.KEYCODE_PAGE_DOWN -> "pagedown"
        android.view.KeyEvent.KEYCODE_COMMA -> ","
        android.view.KeyEvent.KEYCODE_PERIOD -> "."
        android.view.KeyEvent.KEYCODE_MINUS -> "-"
        android.view.KeyEvent.KEYCODE_EQUALS -> "="
        android.view.KeyEvent.KEYCODE_SLASH -> "/"
        android.view.KeyEvent.KEYCODE_SEMICOLON -> ";"
        android.view.KeyEvent.KEYCODE_APOSTROPHE -> "'"
        android.view.KeyEvent.KEYCODE_LEFT_BRACKET -> "["
        android.view.KeyEvent.KEYCODE_RIGHT_BRACKET -> "]"
        android.view.KeyEvent.KEYCODE_BACKSLASH -> "\\"
        android.view.KeyEvent.KEYCODE_GRAVE -> "`"
        in android.view.KeyEvent.KEYCODE_A..android.view.KeyEvent.KEYCODE_Z ->
            ('a' + (code - android.view.KeyEvent.KEYCODE_A)).toString()
        in android.view.KeyEvent.KEYCODE_0..android.view.KeyEvent.KEYCODE_9 ->
            ('0' + (code - android.view.KeyEvent.KEYCODE_0)).toString()
        else -> null
    }
}

/// `ShortcutInput`: a button showing the shortcut; pressed, it takes the
/// next key of a keyboard with its modifiers. Escape or Back leave the
/// shortcut as it was, Delete alone clears it, and pressing the button
/// again stops waiting.
@Composable
fun BernShortcutInput(
    target: String,
    label: String,
    labelHidden: Boolean,
    current: String,
    prompt: String?,
    empty: String?,
    enabled: Boolean,
    commit: (String) -> Unit,
) {
    var recording by remember { mutableStateOf(false) }
    val latest by rememberUpdatedState(commit)
    val take = remember { { keys: String? -> recording = false; if (keys != null) latest(keys) } }
    DisposableEffect(recording, enabled) {
        if (recording && enabled) BernShortcuts.recorder = take else if (recording) recording = false
        onDispose { if (BernShortcuts.recorder === take) BernShortcuts.recorder = null }
    }
    BernControl(
        target, "shortcut_input", label, enabled,
        BernControlActions(edit = { text -> BernShortcuts.normalized(text)?.let { latest(it) } }, value = { current }),
    )
    val shown = if (recording) prompt ?: BernText.string("bern.shortcut.prompt")
    else BernShortcuts.display(current).ifEmpty { empty ?: BernText.string("bern.shortcut.none") }
    val button = @Composable {
        FilledTonalButton(onClick = { recording = !recording }, enabled = enabled, modifier = Modifier.testTag(target)) { Text(shown) }
    }
    if (labelHidden) {
        Box(Modifier.semantics { contentDescription = label }) { button() }
    } else {
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label, Modifier.weight(1f))
            button()
        }
    }
}

/// A control's keyboard shortcut while it is composed; while `active` is
/// false the keys go to the shortcuts composed before it. `escape` is the
/// system's Back as well, a phone's button or gesture and a television's
/// remote: what closes on Escape elsewhere closes on Back, before Back
/// leaves the app. Back reaches the app as a callback, never as a key.
@Composable
fun BernShortcut(
    shortcut: String,
    active: () -> Boolean = { true },
    quiet: Boolean = false,
    hold: ((Boolean) -> Unit)? = null,
    holdAfter: Double = 0.3,
    action: () -> Unit,
) {
    if (!LocalBernPageVisible.current) return
    val token = remember { Any() }
    SideEffect { BernShortcuts.register(token, shortcut, action, active, quiet, hold, holdAfter) }
    DisposableEffect(token) { onDispose { BernShortcuts.remove(token) } }
    if (shortcut == "escape") {
        val current by rememberUpdatedState(action)
        androidx.activity.compose.BackHandler(enabled = active()) {
            if (!BernShortcuts.justTookBack()) current()
        }
    }
}

// MARK: - Default focus

/// `default_focus`: the focus starts on the control once it is composed:
/// a television's remote, or a keyboard, begins there.
@Composable
fun bernDefaultFocus(): Modifier {
    val requester = remember { FocusRequester() }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(requester, pageVisible) {
        if (!pageVisible) return@LaunchedEffect
        // A control waiting for what it acts on cannot take the focus yet.
        repeat(50) {
            if (runCatching { requester.requestFocus() }.getOrDefault(false)) return@LaunchedEffect
            kotlinx.coroutines.delay(100)
        }
    }
    return Modifier.focusRequester(requester)
}

/// `auto_focus`: focuses an input control once when it mounts and its page is
/// visible, even if another control currently holds focus.
@Composable
fun bernAutoFocus(enabled: Boolean): Modifier {
    if (!enabled) return Modifier
    val requester = remember { FocusRequester() }
    val pageVisible = LocalBernPageVisible.current
    var didFocus by remember { mutableStateOf(false) }
    LaunchedEffect(requester, pageVisible) {
        if (!pageVisible || didFocus) return@LaunchedEffect
        didFocus = true
        repeat(10) {
            if (runCatching { requester.requestFocus() }.getOrDefault(false)) return@LaunchedEffect
            kotlinx.coroutines.delay(50)
        }
    }
    return Modifier.focusRequester(requester)
}

// MARK: - Lengths

/// State-backed animated length for callers that defer reads to layout or
/// layer phases (`Modifier.layout`, `Modifier.offset`, `Modifier.graphicsLayer`).
@Composable
fun bernLengthState(value: Dp, motion: BernMotion): State<Dp> {
    val clamped = value.coerceAtLeast(0.dp)
    if (bernReduceMotion()) return rememberUpdatedState(clamped)
    return animateDpAsState(clamped, motion.spec(), label = "length")
}

/// State-backed animated float for callers that defer reads to draw or layer
/// phases (`Modifier.graphicsLayer`, `Modifier.drawBehind`).
@Composable
fun bernFloatState(value: Float, motion: BernMotion): State<Float> {
    if (bernReduceMotion()) return rememberUpdatedState(value)
    return animateFloatAsState(value, motion.spec(), label = "float")
}

/// Deferred layout modifier reading animated width in the layout phase.
fun Modifier.bernAnimatedWidth(width: State<Dp>): Modifier = layout { measurable, constraints ->
    val w = width.value.coerceAtLeast(0.dp).roundToPx().coerceIn(constraints.minWidth, constraints.maxWidth)
    val placeable = measurable.measure(constraints.copy(minWidth = w, maxWidth = w))
    layout(w, placeable.height) { placeable.placeRelative(0, 0) }
}

/// Deferred layout modifier reading animated height in the layout phase.
fun Modifier.bernAnimatedHeight(height: State<Dp>): Modifier = layout { measurable, constraints ->
    val h = height.value.coerceAtLeast(0.dp).roundToPx().coerceIn(constraints.minHeight, constraints.maxHeight)
    val placeable = measurable.measure(constraints.copy(minHeight = h, maxHeight = h))
    layout(placeable.width, h) { placeable.placeRelative(0, 0) }
}

/// Deferred offset modifier reading animated coordinates in the placement phase.
fun Modifier.bernAnimatedOffset(x: State<Dp>, y: State<Dp>): Modifier = offset {
    IntOffset(x.value.roundToPx(), y.value.roundToPx())
}

/// A length that follows state, moving to each new value with `motion`;
/// at once when the system turned animations off. A spring that overshoots
/// zero stops there, since lengths are never negative.
@Composable
fun bernLength(value: Dp, motion: BernMotion): Dp =
    bernLengthState(value, motion).value.coerceAtLeast(0.dp)

@Composable
fun bernFloat(value: Float, motion: BernMotion): Float =
    bernFloatState(value, motion).value

@Composable
fun Modifier.bernOpacity(value: Float, motion: BernMotion? = null): Modifier {
    val clamped = value.coerceIn(0f, 1f)
    if (motion == null || bernReduceMotion()) {
        return this.graphicsLayer { alpha = clamped }
    }
    val moving = bernFloatState(clamped, motion)
    return this.graphicsLayer { alpha = moving.value.coerceIn(0f, 1f) }
}

// MARK: - Shadows

/// The look's shadow, as if lifted off the page, growing and settling with
/// the state's spring; the spring runs only while the shadow changes, and
/// reads are deferred into `graphicsLayer` so animation frames never recompose
/// the parent composable.
@Composable
fun Modifier.bernShadow(look: BernLook, motion: BernMotion, shape: Shape): Modifier {
    val radius = (look.shadowRadius ?: 0.0).toFloat().coerceAtLeast(0f)
    if (bernReduceMotion()) {
        if (radius <= 0f) return this
        val shade = Color.Black.copy(alpha = (look.shadowOpacity ?: 0.2).toFloat())
        return graphicsLayer {
            shadowElevation = radius * density
            this.shape = shape
            clip = false
            ambientShadowColor = shade
            spotShadowColor = shade
        }
    }
    val lifting = remember { androidx.compose.animation.core.Animatable(radius) }
    val animating = lifting.isRunning || lifting.targetValue != radius
    if (animating) {
        LaunchedEffect(radius) { lifting.animateTo(radius, motion.spec()) }
    }
    if (!animating && radius <= 0f) return this
    val shade = Color.Black.copy(alpha = (look.shadowOpacity ?: 0.2).toFloat())
    return graphicsLayer {
        val elevation = lifting.value.coerceAtLeast(0f)
        shadowElevation = elevation * density
        this.shape = shape
        clip = false
        ambientShadowColor = shade
        spotShadowColor = shade
    }
}

// @bern:wear-skip-start
// MARK: - Buttons with content

/// A button that shows its content instead of a label: the style draws its
/// background, shadow and transforms; `label` names it for assistive
/// technologies.
@androidx.compose.ui.UiComposable
@Composable
fun BernContentButton(
    label: String,
    enabled: Boolean,
    style: BernStyle?,
    modifier: Modifier = Modifier,
    shape: BernShape? = null,
    prominent: Boolean = false,
    onDoubleTap: (() -> Unit)? = null,
    repeat: Boolean = false,
    repeatDelayMs: Long = 350L,
    repeatIntervalMs: Long = 100L,
    onClick: () -> Unit,
    content: @Composable @androidx.compose.ui.UiComposable () -> Unit,
) {
    val tapping = modifier
        .bernDoubleTap(enabled, onClick, onDoubleTap)
        .bernRepeat(enabled, repeat, repeatDelayMs, repeatIntervalMs, onClick)
    if (shape?.capsule == true) {
        // A capsule is the platform's button around the content, as it is
        // around a label.
        val height = shape.height
        val sized = (if (height != null) tapping.height(height) else tapping)
            .bernTelevisionFocus(CircleShape)
            .semantics(mergeDescendants = true) { contentDescription = label }
        val padding = if (height != null) PaddingValues(horizontal = 16.dp, vertical = 0.dp) else ButtonDefaults.ContentPadding
        if (prominent) {
            androidx.compose.material3.Button(onClick, sized, enabled, shape = CircleShape, contentPadding = padding) { content() }
        } else {
            FilledTonalButton(onClick, sized, enabled, shape = CircleShape, contentPadding = padding) { content() }
        }
        return
    }
    val interaction = remember { BernInteractions() }
    val pressed = interaction.pressed
    val hovered = interaction.hovered
    val (look, motion) = (style ?: BernStyle()).look(false, hovered, pressed, enabled)
    val palette = bernPalette()
    // A capsule's ends are half its height; a height of its own sizes it.
    val outline = if (shape?.capsule == true) CircleShape else RoundedCornerShape((style?.corner ?: 0.0).dp)
    val sized = shape?.height?.let { tapping.height(it) } ?: tapping
    Box(
        sized
            .bernTransform(look, motion)
            .bernShadow(look, motion, outline)
            .bernTelevisionFocus(outline)
            .clip(outline)
            .background(look.background?.let(palette::color) ?: Color.Transparent)
            .clickable(interaction, ripple(), enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = label },
    ) {
        CompositionLocalProvider(
            LocalContentColor provides (look.foreground?.let(palette::color) ?: LocalContentColor.current),
        ) { content() }
    }
}

// MARK: - Toggle buttons

/// A button that stays pressed while on (`Switch(style: button)`).
@Composable
fun BernToggleButton(
    label: String,
    icon: ImageVector?,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    shape: BernShape? = null,
) {
    val height = shape?.height
    if (icon != null) {
        val sized = if (height != null) modifier.size(height) else modifier
        FilledTonalIconToggleButton(checked, onChange, sized.semantics { contentDescription = label }) {
            Icon(icon, contentDescription = null)
        }
    } else {
        val sized = if (height != null) modifier.height(height) else modifier
        FilterChip(
            selected = checked,
            onClick = { onChange(!checked) },
            label = { Text(label) },
            shape = if (shape?.capsule == true) CircleShape else FilterChipDefaults.shape,
            modifier = sized,
        )
    }
}

// @bern:wear-skip-end

// MARK: - Search in the toolbar

/// Where a query in a search's results says that it found nothing, in
/// place of its own empty view; `null` once it finds something.
val LocalBernSearchEmpty = staticCompositionLocalOf<((String?) -> Unit)?> { null }

// @bern:wear-skip-start
/// A search the toolbar opens over the window: the field on top and its
/// results below it. External entries focus it with `ui.focus`.
@Composable
fun BernToolbarSearch(
    target: String,
    text: String,
    onText: (String) -> Unit,
    prompt: String,
    submit: (() -> Unit)?,
    autoFocus: Boolean = false,
    results: @Composable ColumnScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    var didAutoFocus by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) {
        if (!pageVisible) {
            open = false
        } else if (autoFocus && !didAutoFocus) {
            didAutoFocus = true
            open = true
        }
    }
    BernControl(
        target, "search", prompt,
        actions = BernControlActions(edit = onText, submit = submit, value = { text }, focus = { open = true }),
    )
    IconButton(onClick = { open = true }, modifier = Modifier.testTag(target)) {
        Icon(Icons.Filled.Search, contentDescription = prompt)
    }
    if (open && pageVisible) {
        Dialog(onDismissRequest = { open = false }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
            val focus = remember { FocusRequester() }
            Surface(Modifier.fillMaxSize()) {
              BernPopupContent() {
                Column(Modifier.fillMaxSize().statusBarsPadding()) {
                    Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        TextField(
                            value = text,
                            onValueChange = onText,
                            placeholder = { Text(prompt) },
                            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                            keyboardActions = KeyboardActions(onSearch = { submit?.invoke() }),
                            modifier = Modifier.weight(1f).focusRequester(focus),
                        )
                        IconButton(onClick = { open = false }) {
                            Icon(Icons.Filled.Close, contentDescription = BernText.string("bern.window.done"))
                        }
                    }
                    // The results line up with the field above them; a query
                    // among them that finds nothing says so in the middle of
                    // the room above the keyboard.
                    var empty by remember { mutableStateOf<String?>(null) }
                    val report = remember { { value: String? -> empty = value } }
                    Box(Modifier.fillMaxSize().imePadding()) {
                        CompositionLocalProvider(LocalBernSearchEmpty provides report) {
                            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), content = results)
                        }
                        empty?.let {
                            Box(Modifier.align(Alignment.Center)) { BernUnavailable(it, Icons.Filled.Search, null, null) }
                        }
                    }
                }
              }
            }
            LaunchedEffect(Unit) { focus.requestFocus() }
        }
    }
}

// MARK: - Side panel

/// The side panel of a container: a sheet from the bottom on a phone,
/// shown while `presented`; dismissing it sets `presented` to false.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BernInspector(presented: Boolean, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    if (!presented || !LocalBernPageVisible.current) return
    ModalBottomSheet(onDismissRequest = onDismiss) {
        BernPopupContent {
            Column(
                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                content = content,
            )
        }
    }
}

// MARK: - Notices

/// A short notice that shows when it appears or `key` changes and hides
/// itself after `duration` seconds; read out politely.
@Composable
fun BernToast(text: String, icon: ImageVector?, key: Any, duration: Double, motion: BernMotion) {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(key) {
        shown = true
        delay((duration * 1000).toLong())
        shown = false
    }
    AnimatedVisibility(
        shown,
        enter = fadeIn(if (bernReduceMotion()) tween(150) else motion.spec()) +
            slideInVertically(if (bernReduceMotion()) snap() else motion.spec()) { it / 2 },
        exit = fadeOut(tween(250)),
    ) {
        Surface(
            shape = RoundedCornerShape(50),
            tonalElevation = 3.dp,
            shadowElevation = 6.dp,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        ) {
            Row(
                Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                icon?.let { Icon(it, contentDescription = null) }
                Text(text)
            }
        }
    }
}

// MARK: - Split buttons

/// A toggle linked with a button that shows `content` in a menu, such as
/// the usual settings of what the toggle turns on. External entries turn
/// it on or off with `set_bool` and open the menu with `activate`.
@Composable
fun BernSplitButton(
    target: String,
    label: String,
    icon: ImageVector?,
    more: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    shape: BernShape? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    var showing by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) showing = false }
    BernControl(
        target, "split_button", label,
        actions = BernControlActions(activate = { showing = true }, setBool = onChange, value = { if (checked) "true" else "false" }),
    )
    Row(Modifier.testTag(target), verticalAlignment = Alignment.CenterVertically) {
        BernToggleButton(label, icon, checked, onChange, shape = shape)
        Box {
            IconButton(onClick = { showing = true }, modifier = shape?.height?.let { Modifier.size(it) } ?: Modifier) {
                Icon(Icons.Filled.ArrowDropDown, contentDescription = more)
            }
            DropdownMenu(expanded = showing && pageVisible, onDismissRequest = { showing = false }) {
                BernPopupContent {
                    Column(
                        Modifier.padding(16.dp).widthIn(min = 240.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                        content = content,
                    )
                }
            }
        }
    }
}

// @bern:wear-skip-end

// MARK: - Pictures from the engine

/// Pictures read from a file, content or http(s) URL (the engine's
/// `MediaSource`s and declared resources alike), and the average color of
/// each, for shapes filled from a picture. They are read off the main
/// thread at about the size they are drawn: their own pixels divided by
/// the largest power of two that still covers it. The last 64 MB of
/// pictures read are kept, so a picture shown again appears at once, and a
/// read under way is shared. `BernPictureTries` says when to try again.
object BernPictures {
    private const val KEPT_DEFAULT_LIMIT = 16 shl 20
    private const val RAW_CACHE_LIMIT = 4 shl 20
    private const val MAX_DECODE_SIDE = 1920
    private const val DISK_FILE_LIMIT = 16 shl 20
    private const val DISK_CACHE_LIMIT = 256L shl 20
    private const val DISK_TRIM_TARGET = 192L shl 20
    private const val DISK_TRIM_INTERVAL = 16
    private const val DISK_TOUCH_INTERVAL_MS = 60_000L
    private const val DOWNLOAD_CONCURRENCY = 8
    private const val DOWNLOAD_CONCURRENCY_LOW = 4
    private const val DECODE_CONCURRENCY = 2
    private const val DECODE_CONCURRENCY_LOW = 1

    /// A picture of `width` × `height` pixels, read at 1/`sample` of that.
    class Picture(
        val bitmap: ImageBitmap?,
        val width: Int,
        val height: Int,
        val sample: Int,
        val animated: android.graphics.drawable.Drawable? = null,
    ) {
        val ratio: Float get() = width.toFloat() / maxOf(1, height)
    }

    private val budgetLock = Any()
    private var keptCapacity = KEPT_DEFAULT_LIMIT
    private var rawCapacity = RAW_CACHE_LIMIT
    @Volatile
    private var constrained = false

    internal fun isConstrained(): Boolean = BernHost.lowRam || constrained

    private val kept = object : LruCache<String, Picture>(KEPT_DEFAULT_LIMIT) {
        override fun sizeOf(key: String, value: Picture): Int {
            val animated = value.animated
            if (animated != null) {
                val w = animated.intrinsicWidth.coerceAtLeast(value.width).coerceAtLeast(1)
                val h = animated.intrinsicHeight.coerceAtLeast(value.height).coerceAtLeast(1)
                return (w.toLong() * h.toLong() * 8L).coerceIn(1L, Int.MAX_VALUE.toLong()).toInt()
            }
            val bmp = value.bitmap?.asAndroidBitmap() ?: return 1
            return runCatching { bmp.allocationByteCount }
                .getOrElse { (bmp.width.toLong() * bmp.height.toLong() * 4L).coerceIn(1L, Int.MAX_VALUE.toLong()).toInt() }
                .coerceAtLeast(1)
        }
    }
    private val rawBytes = object : LruCache<String, ByteArray>(RAW_CACHE_LIMIT) {
        override fun sizeOf(key: String, value: ByteArray) = value.size.coerceAtLeast(1)
    }
    enum class Priority { LOW, NORMAL, HIGH }

    private class PriorityGate(private val maxPermits: () -> Int) {
        private class Waiter(val url: String, var priority: Priority, val cont: CancellableContinuation<Unit>, var acquired: Boolean = false)
        private val lock = Any()
        private val queues = Array(3) { ArrayDeque<Waiter>() }
        private var inFlight = 0

        suspend fun <T> withPermit(url: String, priority: Priority, block: suspend () -> T): T {
            acquire(url, priority)
            try { return block() } finally { release() }
        }

        private suspend fun acquire(url: String, priority: Priority) {
            if (synchronized(lock) {
                if (inFlight < maxPermits().coerceAtLeast(1)) { inFlight++; true } else false
            }) return
            var waiter: Waiter? = null
            try {
                suspendCancellableCoroutine<Unit> { cont ->
                    val w = Waiter(url, priority, cont)
                    waiter = w
                    val immediate = synchronized(lock) {
                        if (inFlight < maxPermits().coerceAtLeast(1)) {
                            inFlight++
                            w.acquired = true
                            true
                        } else {
                            queues[priority.ordinal].addLast(w)
                            false
                        }
                    }
                    if (immediate) cont.resume(Unit)
                    else cont.invokeOnCancellation { synchronized(lock) { queues[w.priority.ordinal].remove(w) } }
                }
            } catch (t: Throwable) {
                if (waiter != null && synchronized(lock) {
                    val taken = waiter!!.acquired
                    if (taken) waiter!!.acquired = false
                    taken
                }) release()
                throw t
            }
        }

        fun promote(url: String, priority: Priority) {
            synchronized(lock) {
                for (p in 0 until priority.ordinal) {
                    val it = queues[p].iterator()
                    while (it.hasNext()) {
                        val w = it.next()
                        if (w.url == url) { it.remove(); w.priority = priority; queues[priority.ordinal].addLast(w) }
                    }
                }
            }
        }

        fun wake() {
            val woken = ArrayList<Waiter>()
            synchronized(lock) {
                val limit = maxPermits().coerceAtLeast(1)
                while (inFlight < limit) {
                    val picked = pollNextLocked() ?: break
                    inFlight++
                    woken.add(picked)
                }
            }
            for (w in woken) w.cont.resume(Unit)
        }

        private fun pollNextLocked(): Waiter? {
            for (p in 2 downTo 0) {
                val q = queues[p]
                while (q.isNotEmpty()) {
                    val w = q.removeFirst()
                    if (w.cont.isActive) { w.acquired = true; return w }
                }
            }
            return null
        }

        private fun release() {
            val woken = ArrayList<Waiter>()
            synchronized(lock) {
                inFlight = (inFlight - 1).coerceAtLeast(0)
                val limit = maxPermits().coerceAtLeast(1)
                while (inFlight < limit) {
                    val picked = pollNextLocked() ?: break
                    inFlight++
                    woken.add(picked)
                }
            }
            for (w in woken) w.cont.resume(Unit)
        }
    }

    private val downloading = ConcurrentHashMap<String, Deferred<ByteArray?>>()
    private val downloadWaiters = ConcurrentHashMap<String, java.util.concurrent.atomic.AtomicInteger>()
    private val downloadGate = PriorityGate { if (isConstrained()) DOWNLOAD_CONCURRENCY_LOW else DOWNLOAD_CONCURRENCY }
    private val decodeGate = PriorityGate { if (isConstrained()) DECODE_CONCURRENCY_LOW else DECODE_CONCURRENCY }

    /// Configures memory cache budgets from device heap class and current
    /// constrained-memory state. Called from host startup.
    fun configure(@Suppress("UNUSED_PARAMETER") context: Context) {
        if (BernHost.lowRam) constrained = true
        applyBudget()
    }

    /// Toggles constrained-memory behavior (reduced cache budget, lower
    /// download/decode concurrency, 1x sampling, RGB_565 for opaque JPEGs).
    fun setConstrained(enabled: Boolean) {
        val effective = BernHost.lowRam || enabled
        val previous = constrained
        if (previous == effective) return
        constrained = effective
        applyBudget()
        if (!effective) {
            downloadGate.wake()
            decodeGate.wake()
        }
    }

    /// Trims decoded bitmap and encoded byte caches according to Android's
    /// `ComponentCallbacks2` trim level (including background / UI-hidden).
    @Suppress("DEPRECATION")
    fun trimMemory(level: Int) {
        when {
            level >= android.content.ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN ||
                level >= android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL -> {
                kept.evictAll()
                rawBytes.evictAll()
            }
            level >= android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW -> {
                kept.trimToSize((keptCapacity / 4).coerceAtLeast(1))
                rawBytes.evictAll()
            }
            level >= android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_MODERATE -> {
                kept.trimToSize((keptCapacity / 2).coerceAtLeast(1))
                rawBytes.trimToSize((rawCapacity / 2).coerceAtLeast(1))
            }
        }
    }

    private fun applyBudget() {
        val maxHeap = if (BernHost.memoryClassMb > 0) {
            BernHost.memoryClassMb.toLong() shl 20
        } else {
            Runtime.getRuntime().maxMemory().coerceAtLeast(64L shl 20)
        }
        val low = isConstrained()
        val keptBytes = if (low) {
            (maxHeap / 16L).coerceIn(6L shl 20, 10L shl 20).toInt()
        } else {
            (maxHeap / 12L).coerceIn(10L shl 20, 16L shl 20).toInt()
        }
        val rawBytesCap = if (low) {
            (maxHeap / 64L).coerceIn(1L shl 20, 2L shl 20).toInt()
        } else {
            (maxHeap / 48L).coerceIn(2L shl 20, 4L shl 20).toInt()
        }
        synchronized(budgetLock) {
            if (keptBytes != keptCapacity) {
                keptCapacity = keptBytes
                kept.resize(keptBytes)
            }
            if (rawBytesCap != rawCapacity) {
                rawCapacity = rawBytesCap
                rawBytes.resize(rawBytesCap)
            }
        }
    }
    /// Each picture's proportion once known; 0 for a file that cannot be read.
    private val ratios = android.util.LruCache<String, Float>(512)
    private val averages = mutableStateMapOf<String, Long>()
    private val averaging = HashSet<String>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val listening = java.util.concurrent.atomic.AtomicBoolean(false)
    private val diskWrites = java.util.concurrent.atomic.AtomicInteger(0)
    private val diskTrimming = java.util.concurrent.atomic.AtomicBoolean(false)

    /// Starts hearing of what is worth another try, for the first picture
    /// from the network: the network and the app coming to the front. An
    /// app without such pictures may not read the network's state.
    private fun listen(context: Context, url: String) {
        if (!url.startsWith("http", ignoreCase = true) || !listening.compareAndSet(false, true)) return
        val app = context.applicationContext as android.app.Application
        app.getSystemService(android.net.ConnectivityManager::class.java).registerDefaultNetworkCallback(
            object : android.net.ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: android.net.Network) = BernPictureTries.networkChanged(online = true)
                override fun onLost(network: android.net.Network) = BernPictureTries.networkChanged(online = false)
            },
        )
        app.registerActivityLifecycleCallbacks(object : android.app.Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(activity: android.app.Activity) = BernPictureTries.tryAgain()
            override fun onActivityCreated(activity: android.app.Activity, state: android.os.Bundle?) {}
            override fun onActivityStarted(activity: android.app.Activity) {}
            override fun onActivityPaused(activity: android.app.Activity) {}
            override fun onActivityStopped(activity: android.app.Activity) {}
            override fun onActivitySaveInstanceState(activity: android.app.Activity, state: android.os.Bundle) {}
            override fun onActivityDestroyed(activity: android.app.Activity) {}
        })
    }

    /// The URL of a declared resource.
    fun resource(name: String): String = Uri.fromFile(File(BernResources.root, name)).toString()

    /// The picture at `url` kept from an earlier read.
    fun cached(url: String): Picture? = kept.get(url)

    /// The proportion of the picture at `url` from an earlier read.
    fun known(url: String): Float? = ratios.get(url)?.takeIf { it > 0f }

    /// The proportion of the picture in the file at `url`: from an earlier
    /// read, or else from the file's header alone, read now.
    fun ratio(url: String): Float? {
        ratios.get(url)?.let { return it.takeIf { v -> v > 0f } }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        Uri.parse(url).path?.let { BitmapFactory.decodeFile(it, bounds) }
        val ratio = if (bounds.outWidth > 0 && bounds.outHeight > 0) bounds.outWidth.toFloat() / bounds.outHeight else 0f
        ratios.put(url, ratio)
        return ratio.takeIf { it > 0f }
    }

    /// Cache key for `url`, optionally keyed by quantized static pre-blur radius.
    fun cacheKey(url: String, blur: Float = 0f): String =
        if (blur > 0f) "$url#b=${blur.toInt()}" else url

    /// Where the double-sampled picture at `url` drawn `wide` × `tall` is kept.
    fun twiceKey(url: String, wide: Int, tall: Int, blur: Float = 0f): String =
        if (blur > 0f) "$url#$wide×$tall#b=${blur.toInt()}" else "$url#$wide×$tall"

    /// The picture at `url` drawn `wide` × `tall` pixels (0 for a side that
    /// follows the other) as `fit` places it, double-sampled: read at twice
    /// the pixels it covers, which the GPU halves when it draws it. Squeezed
    /// down from a much larger picture by the GPU alone, its edges would
    /// break up. Each size is kept apart.
    suspend fun twice(
        context: Context,
        url: String,
        wide: Int,
        tall: Int,
        fit: ContentScale,
        blur: Float = 0f,
        priority: Priority = Priority.NORMAL,
    ): Picture? {
        val key = twiceKey(url, wide, tall, blur)
        kept.get(key)?.let { return it }
        listen(context, url)
        val app = context.applicationContext
        val picture = loadPicture(app, url, wide, tall, keep = false, twice = fit, blur = blur, priority = priority) ?: return null
        if (picture.animated == null) {
            kept.put(key, picture)
        }
        return picture
    }

    /// Whether `picture` has the pixels to be drawn `wide` × `tall` (0 for
    /// a side that follows the other).
    fun enough(picture: Picture, wide: Int, tall: Int): Boolean =
        picture.sample <= sample(picture.width, picture.height, wide, tall)

    /// The picture at `url` to be drawn `wide` × `tall` pixels: the one kept
    /// when it is enough, else fetched once per URL and decoded locally at the
    /// needed sample size.
    suspend fun read(
        context: Context,
        url: String,
        wide: Int,
        tall: Int,
        blur: Float = 0f,
        priority: Priority = Priority.NORMAL,
    ): Picture? {
        val key = cacheKey(url, blur)
        kept.get(key)?.takeIf { blur > 0f || enough(it, wide, tall) }?.let { return it }
        listen(context, url)
        val app = context.applicationContext
        return loadPicture(app, url, wide, tall, keep = true, blur = blur, priority = priority)
    }

    private fun isHardware(bitmap: Bitmap): Boolean =
        Build.VERSION.SDK_INT >= 26 && bitmap.config == Bitmap.Config.HARDWARE

    fun average(context: Context, url: String?): BernColor? {
        if (url.isNullOrEmpty()) return null
        averages[url]?.let { return BernColor.Fixed(it, it) }
        if (averaging.add(url)) {
            listen(context, url)
            val app = context.applicationContext
            scope.launch {
                // Never sample pixels directly from a HARDWARE bitmap; reuse an
                // existing software bitmap or decode a tiny 32x32 software thumb.
                val picture = kept.get(url)?.takeIf { candidate ->
                    val bmp = candidate.bitmap?.asAndroidBitmap()
                    bmp != null && !isHardware(bmp)
                }
                    ?: loadPicture(
                        app,
                        url,
                        32,
                        32,
                        keep = false,
                        priority = Priority.LOW,
                        allowAnimated = false,
                        allowHardware = false,
                    )
                    ?: return@launch
                val bmp = picture.bitmap?.asAndroidBitmap() ?: return@launch
                val average = mean(bmp)
                withContext(Dispatchers.Main) { averages[url] = average }
            }
        }
        return null
    }

    private fun isLoopback(url: String): Boolean {
        val rawHost = Uri.parse(url).host?.lowercase() ?: return false
        val host = rawHost.removePrefix("[").removeSuffix("]")
        return host == "127.0.0.1" || host == "localhost" || host == "::1"
    }

    private fun diskKey(url: String): String {
        val bytes = url.toByteArray(Charsets.UTF_8)
        val prime = 0x100000001b3L
        var h1 = -0x340d631b7bdddcdbL
        var h2 = 0x517cc1b727220a95L
        for (b in bytes) {
            val v = b.toLong() and 0xFFL
            h1 = (h1 xor v) * prime
            h2 = (h2 xor (v + 1L)) * prime
        }
        h2 = (h2 xor h1) * prime
        h1 = (h1 xor (h2 ushr 32)) * prime
        val out = CharArray(32)
        hex16(h1, out, 0)
        hex16(h2, out, 16)
        return String(out)
    }

    private fun hex16(value: Long, out: CharArray, offset: Int) {
        val digits = "0123456789abcdef"
        for (i in 0 until 16) {
            out[offset + i] = digits[((value ushr ((15 - i) * 4)) and 0xFL).toInt()]
        }
    }

    private fun diskDir(app: Context): File = File(app.cacheDir, "bern_pictures")

    private fun diskFile(app: Context, url: String): File? {
        val scheme = Uri.parse(url).scheme?.lowercase()
        if ((scheme != "http" && scheme != "https") || isLoopback(url)) return null
        return File(diskDir(app), diskKey(url))
    }

    private fun readDiskCache(app: Context, url: String): ByteArray? {
        val file = diskFile(app, url) ?: return null
        return runCatching {
            if (!file.isFile) return null
            val len = file.length()
            if (len <= 0L || len > DISK_FILE_LIMIT) {
                file.delete()
                return null
            }
            val bytes = file.readBytes()
            val now = System.currentTimeMillis()
            if (now - file.lastModified() > DISK_TOUCH_INTERVAL_MS) {
                file.setLastModified(now)
            }
            bytes
        }.getOrNull()
    }

    private fun writeDiskCache(app: Context, url: String, bytes: ByteArray) {
        if (bytes.isEmpty() || bytes.size > DISK_FILE_LIMIT) return
        val target = diskFile(app, url) ?: return
        val dir = target.parentFile ?: return
        runCatching {
            dir.mkdirs()
            val suffix = (kotlin.random.Random.nextLong() ushr 1).toString(16)
            val tmp = File(dir, "${target.name}.tmp.$suffix")
            try {
                tmp.writeBytes(bytes)
                if (!tmp.renameTo(target)) {
                    target.delete()
                    if (!tmp.renameTo(target)) tmp.delete()
                }
            } catch (error: Throwable) {
                tmp.delete()
                throw error
            }
            if (diskWrites.incrementAndGet() % DISK_TRIM_INTERVAL == 0 && diskTrimming.compareAndSet(false, true)) {
                scope.launch {
                    try {
                        trimDiskCache(dir)
                    } finally {
                        diskTrimming.set(false)
                    }
                }
            }
        }
    }

    private fun trimDiskCache(dir: File) {
        runCatching {
            val entries = dir.listFiles() ?: return
            val now = System.currentTimeMillis()
            val cached = ArrayList<File>(entries.size)
            var total = 0L
            for (file in entries) {
                if (!file.isFile) continue
                if (".tmp." in file.name) {
                    if (now - file.lastModified() > 600_000L) file.delete()
                    continue
                }
                val len = file.length()
                if (len > DISK_FILE_LIMIT) {
                    file.delete()
                    continue
                }
                total += len
                cached.add(file)
            }
            if (total <= DISK_CACHE_LIMIT) return
            cached.sortBy { it.lastModified() }
            for (file in cached) {
                if (total <= DISK_TRIM_TARGET) break
                val len = file.length()
                if (file.delete()) total -= len
            }
        }
    }

    private fun cacheRawBytes(url: String, bytes: ByteArray) {
        if (bytes.size <= rawBytes.maxSize()) {
            rawBytes.put(url, bytes)
        }
    }

    private fun invalidateBytes(app: Context, url: String) {
        rawBytes.remove(url)
        ratios.remove(url)
        runCatching { diskFile(app, url)?.delete() }
    }

    private fun hasImageBounds(url: String, bytes: ByteArray): Boolean {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return false
        ratios.put(url, bounds.outWidth.toFloat() / bounds.outHeight)
        return true
    }

    /// Fetches raw encoded bytes for `url` (memory bytes cache -> disk cache
    /// -> deduplicated network download gated by `downloadGate`).
    private suspend fun fetchBytes(app: Context, url: String, priority: Priority = Priority.NORMAL): ByteArray? {
        rawBytes.get(url)?.let { return it }
        val scheme = Uri.parse(url).scheme?.lowercase()
        if (scheme != "http" && scheme != "https") {
            val bytes = withContext(Dispatchers.IO) {
                runCatching { BernNative.filesRead(url.toByteArray()) }.getOrNull()
            } ?: return null
            cacheRawBytes(url, bytes)
            return bytes
        }
        val deferred = synchronized(downloading) {
            downloadWaiters.getOrPut(url) { java.util.concurrent.atomic.AtomicInteger(0) }.incrementAndGet()
            val existing = downloading[url]
            if (existing != null && !existing.isCancelled) {
                downloadGate.promote(url, priority)
                existing
            } else {
                scope.async { loadNetworkBytes(app, url, priority) }.also { created ->
                    downloading[url] = created
                    created.invokeOnCompletion {
                        synchronized(downloading) {
                            downloading.remove(url, created)
                        }
                    }
                }
            }
        }
        return try {
            deferred.await()
        } finally {
            synchronized(downloading) {
                val count = downloadWaiters[url]
                if (count != null && count.decrementAndGet() <= 0) {
                    downloadWaiters.remove(url)
                    downloading.remove(url)?.cancel()
                }
            }
        }
    }

    private suspend fun loadNetworkBytes(app: Context, url: String, priority: Priority = Priority.NORMAL): ByteArray? {
        rawBytes.get(url)?.let { return it }
        readDiskCache(app, url)?.let { cached ->
            if (hasImageBounds(url, cached)) {
                cacheRawBytes(url, cached)
                return cached
            }
            invalidateBytes(app, url)
        }
        val fetched = BernPictureTries.until(url) {
            downloadGate.withPermit(url, priority) {
                runInterruptible(Dispatchers.IO) {
                    when (val read = BernPictureTries.download(url)) {
                        is BernTry.Came -> {
                            val bytes = read.value
                            if (hasImageBounds(url, bytes)) {
                                BernTry.Came(bytes)
                            } else {
                                invalidateBytes(app, url)
                                BernTry.Refused
                            }
                        }
                        is BernTry.Failed -> read
                    }
                }
            }
        } ?: return null
        cacheRawBytes(url, fetched)
        writeDiskCache(app, url, fetched)
        return fetched
    }

    private suspend fun loadPicture(
        app: Context,
        url: String,
        wide: Int,
        tall: Int,
        keep: Boolean,
        twice: ContentScale? = null,
        blur: Float = 0f,
        priority: Priority = Priority.NORMAL,
        allowAnimated: Boolean = true,
        allowHardware: Boolean = true,
    ): Picture? {
        val uri = Uri.parse(url)
        val scheme = uri.scheme?.lowercase()
        if (scheme == "file" || scheme == "content") {
            return decodeGate.withPermit(url, priority) {
                withContext(Dispatchers.IO) {
                    runCatching { decodeLocal(app, uri, url, scheme, wide, tall, keep, twice, blur, allowAnimated, allowHardware) }.getOrNull()
                }
            }
        }
        while (true) {
            val bytes = fetchBytes(app, url, priority) ?: return null
            val picture = decodeGate.withPermit(url, priority) {
                withContext(Dispatchers.Default) {
                    runCatching { decodeBytes(url, bytes, wide, tall, keep, twice, blur, allowAnimated, allowHardware) }.getOrNull()
                }
            }
            if (picture != null) return picture
            invalidateBytes(app, url)
            if (scheme != "http" && scheme != "https") return null
            var refusedOnce = false
            BernPictureTries.until(url) {
                if (!refusedOnce) {
                    refusedOnce = true
                    BernTry.Refused
                } else {
                    BernTry.Came(Unit)
                }
            } ?: return null
        }
    }

    /// The largest power of two `width` × `height` can be divided by and
    /// still cover `wide` × `tall`.
    private fun sample(width: Int, height: Int, wide: Int, tall: Int): Int {
        if (wide <= 0 && tall <= 0) return 1
        var sample = 1
        while ((wide <= 0 || width / (sample * 2) >= wide) && (tall <= 0 || height / (sample * 2) >= tall)) {
            sample *= 2
        }
        return sample
    }

    /// The mean color over the whole picture: a single scaled pixel would
    /// sample only its middle. Always converts HARDWARE bitmaps safely to a
    /// temporary software bitmap before pixel access.
    private fun mean(bitmap: Bitmap): Long {
        val source = if (isHardware(bitmap)) {
            bitmap.copy(Bitmap.Config.ARGB_8888, false) ?: return 0L
        } else {
            bitmap
        }
        val small = try {
            Bitmap.createScaledBitmap(source, 32, 32, true)
        } finally {
            if (source !== bitmap) source.recycle()
        }
        try {
            var red = 0L
            var green = 0L
            var blue = 0L
            for (y in 0 until 32) for (x in 0 until 32) {
                val pixel = small.getPixel(x, y)
                red += (pixel shr 16) and 0xFF
                green += (pixel shr 8) and 0xFF
                blue += pixel and 0xFF
            }
            val count = 32 * 32
            return ((red / count) shl 16) or ((green / count) shl 8) or (blue / count)
        } finally {
            if (small !== source) small.recycle()
        }
    }

    /// `multiplier` times the pixels a `width` × `height` picture covers drawn
    /// in a `wide` × `tall` frame as `fit` places it; null when it has no more.
    /// Defaults to 1x physical pixels (strictly downsample-only, never upscaling).
    private fun twiceCovered(
        width: Int,
        height: Int,
        wide: Int,
        tall: Int,
        fit: ContentScale,
        multiplier: Int = 1,
    ): Pair<Int, Int>? {
        val w = width.toFloat()
        val h = height.toFloat()
        val (shownWide, shownTall) = when {
            wide > 0 && tall > 0 -> when (fit) {
                ContentScale.FillBounds -> wide.toFloat() to tall.toFloat()
                else -> {
                    val scale = if (fit == ContentScale.Crop) maxOf(wide / w, tall / h) else minOf(wide / w, tall / h)
                    w * scale to h * scale
                }
            }
            wide > 0 -> wide.toFloat() to wide * h / w
            tall > 0 -> tall * w / h to tall.toFloat()
            else -> return null
        }
        val factor = maxOf(multiplier * shownWide / w, multiplier * shownTall / h)
        if (factor >= 1f) return null
        return maxOf(1, kotlin.math.ceil(w * factor).toInt()) to maxOf(1, kotlin.math.ceil(h * factor).toInt())
    }

    /// Enforces `MAX_DECODE_SIDE` cap on top of an optional downsample target
    /// without ever upscaling beyond `(width, height)`.
    private fun cappedTarget(width: Int, height: Int, target: Pair<Int, Int>?): Pair<Int, Int>? {
        var tw = target?.first?.coerceIn(1, width) ?: width
        var th = target?.second?.coerceIn(1, height) ?: height
        val maxSide = maxOf(tw, th)
        if (maxSide > MAX_DECODE_SIDE) {
            val scale = MAX_DECODE_SIDE.toFloat() / maxSide.toFloat()
            tw = maxOf(1, (tw * scale).roundToInt())
            th = maxOf(1, (th * scale).roundToInt())
        }
        return if (tw < width || th < height) tw to th else null
    }

    private fun boxBlur3Pass(bitmap: Bitmap, radius: Int) {
        val w = bitmap.width
        val h = bitmap.height
        val pixels = IntArray(w * h)
        val tmp = IntArray(w * h)
        bitmap.getPixels(pixels, 0, w, 0, 0, w, h)
        val div = radius * 2 + 1
        repeat(3) {
            for (y in 0 until h) {
                val row = y * w
                var sa = 0; var sr = 0; var sg = 0; var sb = 0
                for (i in -radius..radius) {
                    val px = pixels[row + i.coerceIn(0, w - 1)]
                    sa += (px ushr 24) and 0xFF; sr += (px ushr 16) and 0xFF
                    sg += (px ushr 8) and 0xFF; sb += px and 0xFF
                }
                for (x in 0 until w) {
                    tmp[row + x] = ((sa / div) shl 24) or ((sr / div) shl 16) or ((sg / div) shl 8) or (sb / div)
                    val add = pixels[row + (x + radius + 1).coerceIn(0, w - 1)]
                    val rem = pixels[row + (x - radius).coerceIn(0, w - 1)]
                    sa += ((add ushr 24) and 0xFF) - ((rem ushr 24) and 0xFF)
                    sr += ((add ushr 16) and 0xFF) - ((rem ushr 16) and 0xFF)
                    sg += ((add ushr 8) and 0xFF) - ((rem ushr 8) and 0xFF)
                    sb += (add and 0xFF) - (rem and 0xFF)
                }
            }
            for (x in 0 until w) {
                var sa = 0; var sr = 0; var sg = 0; var sb = 0
                for (i in -radius..radius) {
                    val px = tmp[i.coerceIn(0, h - 1) * w + x]
                    sa += (px ushr 24) and 0xFF; sr += (px ushr 16) and 0xFF
                    sg += (px ushr 8) and 0xFF; sb += px and 0xFF
                }
                for (y in 0 until h) {
                    pixels[y * w + x] = ((sa / div) shl 24) or ((sr / div) shl 16) or ((sg / div) shl 8) or (sb / div)
                    val add = tmp[(y + radius + 1).coerceIn(0, h - 1) * w + x]
                    val rem = tmp[(y - radius).coerceIn(0, h - 1) * w + x]
                    sa += ((add ushr 24) and 0xFF) - ((rem ushr 24) and 0xFF)
                    sr += ((add ushr 16) and 0xFF) - ((rem ushr 16) and 0xFF)
                    sg += ((add ushr 8) and 0xFF) - ((rem ushr 8) and 0xFF)
                    sb += (add and 0xFF) - (rem and 0xFF)
                }
            }
        }
        bitmap.setPixels(pixels, 0, w, 0, 0, w, h)
    }

    private fun decodeWith(
        url: String,
        wide: Int,
        tall: Int,
        keep: Boolean,
        twice: ContentScale?,
        blur: Float = 0f,
        allowHardware: Boolean = true,
        pixels: (BitmapFactory.Options) -> Bitmap?,
    ): Picture? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        pixels(bounds)
        val width = bounds.outWidth
        val height = bounds.outHeight
        if (width <= 0 || height <= 0) return null
        ratios.put(url, width.toFloat() / height)
        val constrainedMode = isConstrained()
        val blurCap = if (constrainedMode) 64 else 96
        val rawTarget = if (blur > 0f) {
            null
        } else {
            twice?.let { twiceCovered(width, height, wide, tall, it, 1) }
        }
        val target = if (blur > 0f) null else cappedTarget(width, height, rawTarget)
        val sample = when {
            blur > 0f -> if (width >= height) sample(width, height, blurCap, 0) else sample(width, height, 0, blurCap)
            target != null -> sample(width, height, target.first, target.second)
            else -> sample(width, height, wide.coerceAtMost(MAX_DECODE_SIDE), tall.coerceAtMost(MAX_DECODE_SIDE))
        }
        val opaqueJpeg = bounds.outMimeType.equals("image/jpeg", ignoreCase = true) ||
            bounds.outMimeType.equals("image/jpg", ignoreCase = true)
        val sampledW = maxOf(1, width / sample)
        val sampledH = maxOf(1, height / sample)
        val needsScale = target != null && (sampledW > target.first || sampledH > target.second)
        val directHardware = allowHardware && blur <= 0f && !needsScale && Build.VERSION.SDK_INT >= 26
        val decodeOptions = BitmapFactory.Options().apply {
            inSampleSize = sample
            if (directHardware) {
                inPreferredConfig = Bitmap.Config.HARDWARE
                inMutable = false
            } else if (constrainedMode && blur <= 0f && opaqueJpeg) {
                inPreferredConfig = Bitmap.Config.RGB_565
            }
        }
        var bitmap = pixels(decodeOptions) ?: return null
        if (target != null && !isHardware(bitmap) && (bitmap.width > target.first || bitmap.height > target.second)) {
            val scaled = Bitmap.createScaledBitmap(bitmap, target.first, target.second, true)
            if (scaled !== bitmap) {
                bitmap.recycle()
                bitmap = scaled
            }
        }
        if (blur > 0f && bitmap.width > 1 && bitmap.height > 1) {
            val curMax = maxOf(bitmap.width, bitmap.height)
            var blurScale = 1f
            if (curMax > blurCap) {
                blurScale = blurCap.toFloat() / curMax.toFloat()
                val scaledW = maxOf(1, (bitmap.width * blurScale).roundToInt())
                val scaledH = maxOf(1, (bitmap.height * blurScale).roundToInt())
                val shrunk = Bitmap.createScaledBitmap(bitmap, scaledW, scaledH, true)
                if (shrunk !== bitmap) {
                    bitmap.recycle()
                    bitmap = shrunk
                }
            }
            val radius = (blur * curMax / 240f * blurScale).roundToInt()
                .coerceIn(1, maxOf(1, minOf(bitmap.width, bitmap.height) / 3))
            if (!bitmap.isMutable || bitmap.config != Bitmap.Config.ARGB_8888) {
                val previous = bitmap
                val copied = previous.copy(Bitmap.Config.ARGB_8888, true)
                if (copied != null) {
                    var swapped = false
                    try {
                        boxBlur3Pass(copied, radius)
                        bitmap = copied
                        swapped = true
                    } finally {
                        if (swapped) {
                            if (previous !== copied) previous.recycle()
                        } else {
                            copied.recycle()
                        }
                    }
                }
            } else {
                boxBlur3Pass(bitmap, radius)
            }
        } else if (allowHardware && blur <= 0f && Build.VERSION.SDK_INT >= 26 && !isHardware(bitmap)) {
            // Upload downscaled static bitmap directly into GPU-backed HARDWARE
            // memory and recycle the CPU ashmem copy.
            val hw = runCatching { bitmap.copy(Bitmap.Config.HARDWARE, false) }.getOrNull()
            if (hw != null && hw !== bitmap) {
                bitmap.recycle()
                bitmap = hw
            }
        }
        // Only prepare software bitmaps; HARDWARE bitmaps already live in GPU memory.
        if (!isHardware(bitmap)) bitmap.prepareToDraw()
        val picture = Picture(bitmap.asImageBitmap(), width, height, sample)
        if (keep) {
            val key = cacheKey(url, blur)
            synchronized(kept) {
                if (blur > 0f || kept.get(key)?.let { it.sample < sample } != true) kept.put(key, picture)
            }
        }
        return picture
    }

    @androidx.annotation.RequiresApi(28)
    private fun decodeStaticHardwareApi28(
        url: String,
        source: android.graphics.ImageDecoder.Source,
        wide: Int,
        tall: Int,
        keep: Boolean,
        twice: ContentScale?,
    ): Picture? {
        var width = 0
        var height = 0
        var computedSample = 1
        val bitmap = runCatching {
            android.graphics.ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                width = info.size.width
                height = info.size.height
                decoder.allocator = android.graphics.ImageDecoder.ALLOCATOR_HARDWARE
                decoder.isMutableRequired = false
                if (isConstrained()) {
                    decoder.memorySizePolicy = android.graphics.ImageDecoder.MEMORY_POLICY_LOW_RAM
                }
                val rawTarget = twice?.let { twiceCovered(width, height, wide, tall, it, 1) }
                    ?: if (wide > 0 || tall > 0) {
                        val s = sample(width, height, wide.coerceAtMost(MAX_DECODE_SIDE), tall.coerceAtMost(MAX_DECODE_SIDE))
                        computedSample = s
                        if (s > 1) maxOf(1, width / s) to maxOf(1, height / s) else null
                    } else null
                val target = cappedTarget(width, height, rawTarget)
                if (target != null && (width > target.first || height > target.second)) {
                    computedSample = sample(width, height, target.first, target.second)
                    decoder.setTargetSize(target.first, target.second)
                }
            }
        }.getOrNull() ?: return null
        if (width <= 0 || height <= 0) {
            bitmap.recycle()
            return null
        }
        ratios.put(url, width.toFloat() / height)
        val picture = Picture(bitmap.asImageBitmap(), width, height, computedSample)
        if (keep) {
            val key = cacheKey(url, 0f)
            synchronized(kept) {
                if (kept.get(key)?.let { it.sample < computedSample } != true) kept.put(key, picture)
            }
        }
        return picture
    }

    private fun isGifHeader(bytes: ByteArray, length: Int = bytes.size): Boolean {
        val limit = minOf(length, bytes.size)
        return limit >= 6 &&
            bytes[0] == 'G'.code.toByte() &&
            bytes[1] == 'I'.code.toByte() &&
            bytes[2] == 'F'.code.toByte() &&
            bytes[3] == '8'.code.toByte() &&
            (bytes[4] == '7'.code.toByte() || bytes[4] == '9'.code.toByte()) &&
            bytes[5] == 'a'.code.toByte()
    }

    private fun isAnimatedWebpHeader(bytes: ByteArray, length: Int = bytes.size): Boolean {
        val limit = minOf(length, bytes.size)
        if (limit < 12) return false
        if (bytes[0] != 'R'.code.toByte() ||
            bytes[1] != 'I'.code.toByte() ||
            bytes[2] != 'F'.code.toByte() ||
            bytes[3] != 'F'.code.toByte() ||
            bytes[8] != 'W'.code.toByte() ||
            bytes[9] != 'E'.code.toByte() ||
            bytes[10] != 'B'.code.toByte() ||
            bytes[11] != 'P'.code.toByte()
        ) {
            return false
        }
        val scanLimit = minOf(limit, 4096)
        var offset = 12
        while (offset + 8 <= scanLimit) {
            val b0 = bytes[offset]
            val b1 = bytes[offset + 1]
            val b2 = bytes[offset + 2]
            val b3 = bytes[offset + 3]
            val chunkSize = (bytes[offset + 4].toLong() and 0xFFL) or
                ((bytes[offset + 5].toLong() and 0xFFL) shl 8) or
                ((bytes[offset + 6].toLong() and 0xFFL) shl 16) or
                ((bytes[offset + 7].toLong() and 0xFFL) shl 24)
            if (b0 == 'V'.code.toByte() && b1 == 'P'.code.toByte() && b2 == '8'.code.toByte() && b3 == 'X'.code.toByte()) {
                return chunkSize >= 10L && offset + 8 < limit && (bytes[offset + 8].toInt() and 0x02) != 0
            }
            if (b0 == 'A'.code.toByte() && b1 == 'N'.code.toByte() && b2 == 'I'.code.toByte() && b3 == 'M'.code.toByte()) {
                return true
            }
            if (b0 == 'V'.code.toByte() && b1 == 'P'.code.toByte() && b2 == '8'.code.toByte() &&
                (b3 == ' '.code.toByte() || b3 == 'L'.code.toByte())
            ) {
                return false
            }
            val paddedSize = chunkSize + (chunkSize and 1L)
            val next = offset.toLong() + 8L + paddedSize
            if (next <= offset.toLong() || next > scanLimit.toLong()) return false
            offset = next.toInt()
        }
        return false
    }

    private fun isAnimatedHeader(bytes: ByteArray, length: Int = bytes.size): Boolean =
        isGifHeader(bytes, length) || isAnimatedWebpHeader(bytes, length)

    private fun isLocalAnimated(context: Context, uri: Uri, scheme: String): Boolean {
        val header = ByteArray(32)
        val read = runCatching {
            val stream = if (scheme == "file") {
                uri.path?.let { java.io.FileInputStream(it) }
            } else {
                context.contentResolver.openInputStream(uri)
            }
            stream?.use { input ->
                var total = 0
                while (total < header.size) {
                    val n = input.read(header, total, header.size - total)
                    if (n <= 0) break
                    total += n
                }
                total
            } ?: 0
        }.getOrDefault(0)
        return read >= 6 && isAnimatedHeader(header, read)
    }

    @androidx.annotation.RequiresApi(28)
    private fun decodeAnimatedGifApi28(
        url: String,
        source: android.graphics.ImageDecoder.Source,
        wide: Int,
        tall: Int,
        twice: ContentScale?,
    ): Picture? {
        var width = 0
        var height = 0
        val drawable = runCatching {
            android.graphics.ImageDecoder.decodeDrawable(source) { decoder, info, _ ->
                width = info.size.width
                height = info.size.height
                val target = cappedTarget(
                    width,
                    height,
                    twice?.let { twiceCovered(width, height, wide, tall, it, 1) },
                )
                if (target != null && (width > target.first || height > target.second)) {
                    decoder.setTargetSize(target.first, target.second)
                }
            }
        }.getOrNull() ?: return null
        if (drawable !is android.graphics.drawable.AnimatedImageDrawable) return null
        val w = width.coerceAtLeast(drawable.intrinsicWidth).coerceAtLeast(1)
        val h = height.coerceAtLeast(drawable.intrinsicHeight).coerceAtLeast(1)
        ratios.put(url, w.toFloat() / h)
        // Do not store AnimatedImageDrawable in shared `kept`: each view owns its
        // own callback and start/stop lifecycle, while encoded bytes stay in `rawBytes`.
        return Picture(bitmap = null, width = w, height = h, sample = 1, animated = drawable)
    }

    @androidx.annotation.RequiresApi(28)
    private fun decodeAnimatedGifBytesApi28(
        url: String,
        bytes: ByteArray,
        wide: Int,
        tall: Int,
        twice: ContentScale?,
    ): Picture? {
        val source = android.graphics.ImageDecoder.createSource(ByteBuffer.wrap(bytes))
        return decodeAnimatedGifApi28(url, source, wide, tall, twice)
    }

    @androidx.annotation.RequiresApi(28)
    private fun decodeAnimatedGifLocalApi28(
        context: Context,
        uri: Uri,
        url: String,
        scheme: String,
        wide: Int,
        tall: Int,
        twice: ContentScale?,
    ): Picture? {
        val source = if (scheme == "file") {
            uri.path?.let { android.graphics.ImageDecoder.createSource(File(it)) }
        } else {
            android.graphics.ImageDecoder.createSource(context.contentResolver, uri)
        } ?: return null
        return decodeAnimatedGifApi28(url, source, wide, tall, twice)
    }

    private fun decodeBytes(
        url: String,
        bytes: ByteArray,
        wide: Int,
        tall: Int,
        keep: Boolean,
        twice: ContentScale? = null,
        blur: Float = 0f,
        allowAnimated: Boolean = true,
        allowHardware: Boolean = true,
    ): Picture? {
        if (allowAnimated && blur <= 0f && Build.VERSION.SDK_INT >= 28 && isAnimatedHeader(bytes)) {
            decodeAnimatedGifBytesApi28(url, bytes, wide, tall, twice)?.let { return it }
        }
        if (allowHardware && blur <= 0f && Build.VERSION.SDK_INT >= 28) {
            val source = android.graphics.ImageDecoder.createSource(ByteBuffer.wrap(bytes))
            decodeStaticHardwareApi28(url, source, wide, tall, keep, twice)?.let { return it }
        }
        return decodeWith(url, wide, tall, keep, twice, blur, allowHardware) { options ->
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        }
    }

    private fun decodeLocal(
        context: Context,
        uri: Uri,
        url: String,
        scheme: String,
        wide: Int,
        tall: Int,
        keep: Boolean,
        twice: ContentScale? = null,
        blur: Float = 0f,
        allowAnimated: Boolean = true,
        allowHardware: Boolean = true,
    ): Picture? {
        if (allowAnimated && blur <= 0f && Build.VERSION.SDK_INT >= 28 && isLocalAnimated(context, uri, scheme)) {
            decodeAnimatedGifLocalApi28(context, uri, url, scheme, wide, tall, twice)?.let { return it }
        }
        if (allowHardware && blur <= 0f && Build.VERSION.SDK_INT >= 28) {
            val source = if (scheme == "file") {
                uri.path?.let { android.graphics.ImageDecoder.createSource(File(it)) }
            } else {
                android.graphics.ImageDecoder.createSource(context.contentResolver, uri)
            }
            if (source != null) {
                decodeStaticHardwareApi28(url, source, wide, tall, keep, twice)?.let { return it }
            }
        }
        return decodeWith(url, wide, tall, keep, twice, blur, allowHardware) { options ->
            if (scheme == "file") {
                BitmapFactory.decodeFile(uri.path, options)
            } else {
                context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
            }
        }
    }
}

/// A picture from a `MediaSource`, or from a declared resource with its
/// proportion `ratio` when its frame follows that. It is read at the size
/// it is drawn and again when it grows past what was read; until it is
/// read, its frame keeps the declared size.
@Composable
fun BernImageURL(
    url: String?,
    label: String?,
    width: Dp?,
    height: Dp?,
    fit: ContentScale,
    corner: Dp? = null,
    template: Boolean = false,
    aspect: Float? = null,
    ratio: Float? = null,
    twice: Boolean = false,
    covers: Boolean = false,
    maxSide: Dp? = null,
    saturation: Float? = null,
    blur: Float = 0f,
    placeholder: (@Composable () -> Unit)? = null,
) {
    // A frame that fills its container's width is read at the width it
    // was laid out at, unless `maxSide` already bounds what is needed.
    val fills = width == null && height == null && maxSide == null
    var laid by remember { mutableIntStateOf(0) }
    // The pixels it is drawn at; a side that follows the picture's own
    // proportion does not count (0).
    val density = LocalDensity.current
    val px = { length: Dp -> with(density) { maxOf(1, length.roundToPx()) } }
    val cap = maxSide?.let(px)
    val clampSide = { v: Int -> if (cap != null && v > cap) cap else v }
    val wide = clampSide(when {
        width != null -> px(width)
        maxSide != null && height == null -> cap ?: 0
        height == null -> laid
        aspect != null -> px(height * aspect)
        else -> 0
    })
    val tall = clampSide(when {
        height != null -> px(height)
        maxSide != null && width == null -> if (aspect != null && wide > 0) maxOf(1, (wide / aspect).roundToInt()) else (cap ?: 0)
        aspect != null && wide > 0 -> maxOf(1, (wide / aspect).roundToInt())
        else -> 0
    })
    val reducedMotion = bernReduceMotion()
    val pageVisible = LocalBernPageVisible.current
    val doubleSample = twice || maxSide != null
    // Exact-size 1x physical pixel decode (`doubleSample`), strictly downsample-only.
    // Retain the previously decoded bitmap while a new non-empty URL decodes
    // (stale-while-revalidate) so switching sources never flashes blank.
    val activeUrl = url?.takeIf { it.isNotEmpty() }
    val key = if (activeUrl == null) null else if (doubleSample) BernPictures.twiceKey(activeUrl, wide, tall, blur) else BernPictures.cacheKey(activeUrl, blur)
    val syncCached = if (pageVisible) key?.let(BernPictures::cached) else null
    var picture by remember { mutableStateOf(syncCached) }
    var pictureUrl by remember { mutableStateOf(if (syncCached != null) activeUrl else null) }
    var finishedUrl by remember { mutableStateOf<String?>(if (syncCached != null) activeUrl else null) }
    var fading by remember { mutableStateOf(false) }
    val alpha = remember { Animatable(1f) }
    val shown = if (activeUrl == null || !pageVisible) null else syncCached ?: picture
    val activeFade = fading && !reducedMotion && pictureUrl == activeUrl
    val finished = finishedUrl == activeUrl
    val proportion = aspect ?: shown?.ratio ?: ratio ?: activeUrl?.let(BernPictures::known)
    val frame = bernPictureFrame(width, height, proportion, corner, covers)
    val modifier = if (fills) frame.onSizeChanged { laid = it.width } else frame
    val priority = if (covers || (width != null && width >= 180.dp)) BernPictures.Priority.HIGH else BernPictures.Priority.NORMAL
    val context = LocalContext.current
    LaunchedEffect(activeUrl, wide, tall, doubleSample, blur.toInt(), pageVisible) {
        if (!pageVisible) {
            // Release strong reference to decoded surface while this KeepAlive
            // page is hidden; returning hits BernPictures.cached synchronously
            // when still warm or re-decodes cleanly if evicted.
            fading = false
            alpha.snapTo(1f)
            picture = null
            pictureUrl = null
            finishedUrl = null
            return@LaunchedEffect
        }
        if (activeUrl == null) {
            fading = false
            alpha.snapTo(1f)
            picture = null
            pictureUrl = null
            finishedUrl = null
            return@LaunchedEffect
        }
        if (syncCached != null) {
            fading = false
            alpha.snapTo(1f)
            picture = syncCached
            pictureUrl = activeUrl
            finishedUrl = activeUrl
            return@LaunchedEffect
        }
        if (fills && wide == 0) return@LaunchedEffect
        val hadPicture = picture != null
        if (!doubleSample && blur <= 0f && pictureUrl == activeUrl && picture?.let { BernPictures.enough(it, wide, tall) } == true) {
            fading = false
            alpha.snapTo(1f)
            finishedUrl = activeUrl
            return@LaunchedEffect
        }
        val loaded = if (doubleSample) {
            BernPictures.twice(context, activeUrl, wide, tall, fit, blur, priority)
        } else {
            BernPictures.read(context, activeUrl, wide, tall, blur, priority)
        }
        if (loaded != null) {
            if (!hadPicture && !reducedMotion) {
                alpha.snapTo(0f)
                fading = true
                picture = loaded
                pictureUrl = activeUrl
                finishedUrl = activeUrl
                alpha.animateTo(1f, tween(250))
                fading = false
            } else {
                fading = false
                alpha.snapTo(1f)
                picture = loaded
                pictureUrl = activeUrl
                finishedUrl = activeUrl
            }
        } else {
            fading = false
            alpha.snapTo(1f)
            picture = null
            pictureUrl = null
            finishedUrl = activeUrl
        }
    }
    if (shown != null) {
        val colorFilter = when {
            template -> androidx.compose.ui.graphics.ColorFilter.tint(LocalContentColor.current, androidx.compose.ui.graphics.BlendMode.SrcIn)
            saturation != null && saturation < 0.999f -> androidx.compose.ui.graphics.ColorFilter.colorMatrix(
                androidx.compose.ui.graphics.ColorMatrix().apply { setToSaturation(saturation.coerceIn(0f, 1f)) }
            )
            else -> null
        }
        val imageModifier = if (activeFade) {
            modifier.graphicsLayer { this.alpha = alpha.value }
        } else {
            modifier
        }
        val animated = shown.animated
        val bitmap = shown.bitmap
        if (animated != null && blur <= 0f) {
            val tintArgb = LocalContentColor.current.toArgb()
            val scaleType = when (fit) {
                ContentScale.Crop -> android.widget.ImageView.ScaleType.CENTER_CROP
                ContentScale.FillBounds -> android.widget.ImageView.ScaleType.FIT_XY
                else -> android.widget.ImageView.ScaleType.FIT_CENTER
            }
            val viewFilter: android.graphics.ColorFilter? = when {
                template -> android.graphics.PorterDuffColorFilter(tintArgb, android.graphics.PorterDuff.Mode.SRC_IN)
                saturation != null && saturation < 0.999f -> android.graphics.ColorMatrixColorFilter(
                    android.graphics.ColorMatrix().apply { setSaturation(saturation.coerceIn(0f, 1f)) }
                )
                else -> null
            }
            AndroidView(
                modifier = imageModifier,
                factory = { ctx -> android.widget.ImageView(ctx) },
                update = { view ->
                    if (view.drawable !== animated) {
                        (view.drawable as? android.graphics.drawable.Animatable)?.stop()
                        view.setImageDrawable(animated)
                    }
                    view.scaleType = scaleType
                    view.colorFilter = viewFilter
                    view.contentDescription = label
                    view.importantForAccessibility = if (label != null) {
                        android.view.View.IMPORTANT_FOR_ACCESSIBILITY_YES
                    } else {
                        android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
                    }
                    val anim = animated as? android.graphics.drawable.Animatable
                    if (anim != null) {
                        if (reducedMotion) {
                            anim.stop()
                        } else if (!anim.isRunning) {
                            anim.start()
                        }
                    }
                },
                onRelease = { view ->
                    (view.drawable as? android.graphics.drawable.Animatable)?.stop()
                    view.setImageDrawable(null)
                },
            )
        } else if (bitmap != null) {
            Image(
                bitmap,
                contentDescription = label,
                modifier = imageModifier,
                contentScale = fit,
                colorFilter = colorFilter,
            )
        }
    } else if (placeholder != null) {
        Box(
            modifier.semantics { if (label != null) contentDescription = label },
            contentAlignment = Alignment.Center,
        ) { placeholder() }
    } else if (activeUrl != null && !finished && !covers && pageVisible) {
        val skeletonAlphaState = bernSkeletonAlphaState(0.07f, true)
        val skeletonColor = LocalContentColor.current
        Box(
            modifier
                .drawBehind { drawRect(skeletonColor.copy(alpha = skeletonAlphaState.value)) }
                .semantics { if (label != null) contentDescription = label }
        )
    } else {
        Box(modifier.semantics { if (label != null) contentDescription = label })
    }
}

// MARK: - Clipboard

/// The text on the clipboard, for controls with `paste:`.
object BernClipboard {
    private var context: Context? = null

    /// Called from the activity's `onCreate`.
    fun register(activity: ComponentActivity) {
        context = activity.applicationContext
    }

    /// Runs `then` with the clipboard's text; a clipboard without text
    /// leaves it alone.
    fun paste(then: (String) -> Unit) {
        val context = context ?: return
        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? android.content.ClipboardManager ?: return
        val clip = clipboard.primaryClip ?: return
        if (clip.itemCount == 0) return
        val text = clip.getItemAt(0).coerceToText(context)?.toString()
        if (!text.isNullOrEmpty()) then(text)
    }
}

// MARK: - Files

/// The kinds of file a control takes (`files:`), the system's document
/// picker, files dropped on the window and files other apps open with
/// this one.
object BernFiles {
    /// Extensions each category takes besides the system's own types.
    private val extensions: Map<String, List<String>> = mapOf(/*bern:file-extensions*/)
    /// The kinds of `[[app.opens]]`: what no drop takes goes to the engine.
    private const val engineKinds = "/*bern:engine-opens*/"
    private var pick: ActivityResultLauncher<Array<String>>? = null
    private var pickFolder: ActivityResultLauncher<Uri?>? = null
    private var pickPhoto: ActivityResultLauncher<PickVisualMediaRequest>? = null
    private var pickManyLauncher: ActivityResultLauncher<Array<String>>? = null
    private var pickManyPhotos: ActivityResultLauncher<PickVisualMediaRequest>? = null
    private var saveLauncher: ActivityResultLauncher<String>? = null
    private var allFilesPage: ActivityResultLauncher<Intent>? = null
    private var storagePermissions: ActivityResultLauncher<Array<String>>? = null
    private var picked: ((String) -> Unit)? = null
    private var pickedMany: ((List<String>) -> Unit)? = null
    private var saved: ((String) -> Unit)? = null
    private var context: Context? = null
    private val openers = LinkedHashMap<Any, Pair<String, (String) -> Unit>>()
    private val waiting = ArrayList<String>()

    /// Called from the activity's `onCreate`, before it starts.
    fun register(activity: ComponentActivity) {
        context = activity.applicationContext
        pick = activity.registerForActivityResult(ActivityResultContracts.OpenDocument()) { give(it) }
        pickFolder = activity.registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { give(it) }
        pickPhoto = activity.registerForActivityResult(ActivityResultContracts.PickVisualMedia()) { give(it) }
        pickManyLauncher = activity.registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { giveMany(it) }
        pickManyPhotos = activity.registerForActivityResult(ActivityResultContracts.PickMultipleVisualMedia()) { giveMany(it) }
        saveLauncher = activity.registerForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { giveSaved(it) }
        allFilesPage = activity.registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { BernNative.allFilesAnswered() }
        storagePermissions = activity.registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { BernNative.allFilesAnswered() }
        opened(activity.intent)
    }

    /// `<shared>/Android/data/<package>/files`, created by the system when
    /// missing. Needs no runtime permission; empty when external storage is
    /// unavailable or not writable.
    fun externalFilesDir(context: Context): String {
        val dir = context.getExternalFilesDir(null) ?: return ""
        if (android.os.Environment.getExternalStorageState(dir) != android.os.Environment.MEDIA_MOUNTED) {
            return ""
        }
        if (!dir.isDirectory && !dir.mkdirs()) {
            return ""
        }
        return dir.absolutePath
    }

    /// Whether the engine may reach every file on shared storage by path.
    fun allFilesAllowed(context: Context): Boolean =
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            android.os.Environment.isExternalStorageManager()
        } else {
            context.checkSelfPermission(android.Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                android.content.pm.PackageManager.PERMISSION_GRANTED
        }

    /// Let the user allow that: the app's page in the system's settings from
    /// Android 11, the storage permissions before. The engine hears when the
    /// user is back.
    fun askAllFiles(context: Context) {
        val declared = context.packageManager
            .getPackageInfo(context.packageName, android.content.pm.PackageManager.GET_PERMISSIONS)
            .requestedPermissions
        check(declared?.contains(android.Manifest.permission.MANAGE_EXTERNAL_STORAGE) == true) {
            "The Android target does not declare all_files_access"
        }
        if (android.os.Build.VERSION.SDK_INT < 30) {
            checkNotNull(storagePermissions) { "The app has no activity" }.launch(
                arrayOf(android.Manifest.permission.READ_EXTERNAL_STORAGE, android.Manifest.permission.WRITE_EXTERNAL_STORAGE),
            )
            return
        }
        val page = checkNotNull(allFilesPage) { "The app has no activity" }
        try {
            page.launch(
                Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${context.packageName}")),
            )
        } catch (missing: android.content.ActivityNotFoundException) {
            // Some systems only have the list of all apps.
            page.launch(Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        }
    }

    private fun give(uri: Uri?) {
        val then = picked
        picked = null
        if (uri == null || then == null) return
        // Readable after the app restarts too.
        runCatching {
            val access = Intent.FLAG_GRANT_READ_URI_PERMISSION or
                (if (android.provider.DocumentsContract.isTreeUri(uri)) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0)
            context?.contentResolver?.takePersistableUriPermission(uri, access)
        }.recoverCatching {
            // A read-only provider may refuse a write grant while still
            // allowing a selected folder to be imported after a restart.
            context?.contentResolver?.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        then(uri.toString())
    }

    private fun giveMany(uris: List<Uri>) {
        val then = pickedMany
        pickedMany = null
        if (uris.isEmpty() || then == null) return
        val out = ArrayList<String>(uris.size)
        for (uri in uris) {
            runCatching {
                context?.contentResolver?.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            out.add(uri.toString())
        }
        then(out)
    }

    private fun giveSaved(uri: Uri?) {
        val then = saved
        saved = null
        if (uri == null || then == null) return
        runCatching {
            context?.contentResolver?.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
        }
        then(uri.toString())
    }

    private fun words(kinds: String) = kinds.split(' ').filter { it.isNotEmpty() }

    /// Asks for one file of `kinds` with the system's document picker.
    fun pick(kinds: String, then: (String) -> Unit) {
        if (pick == null || pickFolder == null) {
            BernHost.failure = BernFailure(null, "platform_unavailable", "The app has no activity for selecting documents")
            return
        }
        picked = then
        try {
            if (words(kinds) == listOf("photo") && pickPhoto != null) {
                pickPhoto!!.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            } else if (words(kinds) == listOf("folder")) {
                pickFolder!!.launch(null)
            } else {
                pick!!.launch(mimeTypes(kinds))
            }
        } catch (missing: android.content.ActivityNotFoundException) {
            picked = null
            BernHost.failure = BernFailure(null, "platform_unavailable", "This device has no system document picker")
        } catch (denied: SecurityException) {
            picked = null
            BernHost.failure = BernFailure(null, "permission_denied", denied.message ?: "The system refused document access")
        }
    }

    /// Asks for one or more files of `kinds` with the system's document picker.
    fun pickMany(kinds: String, then: (List<String>) -> Unit) {
        if (pickManyLauncher == null) {
            BernHost.failure = BernFailure(null, "platform_unavailable", "The app has no activity for selecting documents")
            return
        }
        pickedMany = then
        try {
            if (words(kinds) == listOf("photo") && pickManyPhotos != null) {
                pickManyPhotos!!.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            } else {
                pickManyLauncher!!.launch(mimeTypes(kinds))
            }
        } catch (missing: android.content.ActivityNotFoundException) {
            pickedMany = null
            BernHost.failure = BernFailure(null, "platform_unavailable", "This device has no system document picker")
        } catch (denied: SecurityException) {
            pickedMany = null
            BernHost.failure = BernFailure(null, "permission_denied", denied.message ?: "The system refused document access")
        }
    }

    /// Asks for a destination document URI via Android's Storage Access Framework.
    fun save(kinds: String, suggestedName: String?, then: (String) -> Unit) {
        if (saveLauncher == null) {
            BernHost.failure = BernFailure(null, "platform_unavailable", "The app has no activity for saving documents")
            return
        }
        saved = then
        val name = if (!suggestedName.isNullOrEmpty()) suggestedName else "Untitled"
        try {
            saveLauncher!!.launch(name)
        } catch (missing: android.content.ActivityNotFoundException) {
            saved = null
            BernHost.failure = BernFailure(null, "platform_unavailable", "This device has no system save picker")
        } catch (denied: SecurityException) {
            saved = null
            BernHost.failure = BernFailure(null, "permission_denied", denied.message ?: "The system refused document save access")
        }
    }

    fun mimeTypes(kinds: String): Array<String> {
        val types = LinkedHashSet<String>()
        for (word in words(kinds)) {
            when {
                word.startsWith(".") -> types.add(mimeType(word.drop(1)))
                word == "video" -> types.add("video/*")
                word == "audio" -> types.add("audio/*")
                word == "picture" || word == "photo" -> types.add("image/*")
                else -> types.add("*/*")
            }
            for (ext in extensions[word].orEmpty()) types.add(mimeType(ext))
        }
        return types.toTypedArray()
    }

    private fun mimeType(ext: String): String =
        MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"

    /// Whether `url` names a file of `kinds`: by its extension, or by the
    /// type the system knows for it.
    fun accepts(url: String, kinds: String): Boolean {
        val words = words(kinds)
        if ("any" in words) return true
        val uri = Uri.parse(url)
        val name = displayName(uri) ?: uri.lastPathSegment ?: ""
        val ext = name.substringAfterLast('.', "").lowercase()
        val type = context?.contentResolver?.takeIf { uri.scheme == "content" }?.getType(uri)
            ?: mimeType(ext)
        return words.any { word ->
            when {
                word.startsWith(".") -> ext == word.drop(1)
                word == "folder" -> type == android.provider.DocumentsContract.Document.MIME_TYPE_DIR || uri.path?.endsWith("/") == true
                else -> ext in extensions[word].orEmpty() || when (word) {
                    "video" -> type.startsWith("video/")
                    "audio" -> type.startsWith("audio/")
                    "picture", "photo" -> type.startsWith("image/")
                    else -> false
                }
            }
        }
    }

    private fun displayName(uri: Uri): String? {
        if (uri.scheme != "content") return null
        return runCatching {
            context?.contentResolver?.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }
        }.getOrNull()
    }

    fun register(token: Any, kinds: String, give: (String) -> Unit) {
        openers[token] = kinds to give
        deliver()
    }

    fun unregister(token: Any) {
        openers.remove(token)
    }

    /// Files another app opens with this one: a drop that takes their kind
    /// gets each, else the engine if `[[app.opens]]` declares it; the others
    /// wait for such a drop to be on screen.
    fun opened(intent: Intent?) {
        val uris: List<Uri> = when (intent?.action) {
            Intent.ACTION_VIEW -> listOfNotNull(intent.data)
            Intent.ACTION_SEND -> listOfNotNull(
                if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION") intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                },
            )
            Intent.ACTION_SEND_MULTIPLE -> (
                if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION") intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                }
            ).orEmpty()
            else -> emptyList()
        }
        if (uris.isEmpty()) return
        uris.mapTo(waiting) { it.toString() }
        deliver()
    }

    private fun deliver() {
        val urls = ArrayList(waiting)
        waiting.clear()
        for (url in urls) {
            val opener = openers.values.firstOrNull { accepts(url, it.first) }
            when {
                opener != null -> opener.second.invoke(url)
                engineKinds.isNotEmpty() && accepts(url, engineKinds) ->
                    BernNative.filesOpened(url.toByteArray())
                openers.isEmpty() -> waiting.add(url)
            }
        }
    }
}

/// Content that takes a file of `kinds` dropped onto it. `over` follows
/// whether such a file is held above it; with `opens`, it also takes the
/// files other apps open with this one.
@Composable
fun BernDrop(
    kinds: String,
    over: ((Boolean) -> Unit)?,
    opens: Boolean,
    give: (String) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val token = remember { Any() }
    if (opens) {
        SideEffect { BernFiles.register(token, kinds, give) }
        DisposableEffect(token) { onDispose { BernFiles.unregister(token) } }
    }
    val activity = LocalContext.current as? android.app.Activity
    val target = remember(kinds, give) {
        object : DragAndDropTarget {
            override fun onEntered(event: DragAndDropEvent) { over?.invoke(true) }
            override fun onExited(event: DragAndDropEvent) { over?.invoke(false) }
            override fun onEnded(event: DragAndDropEvent) { over?.invoke(false) }
            override fun onDrop(event: DragAndDropEvent): Boolean {
                over?.invoke(false)
                val drag = event.toAndroidDragEvent()
                activity?.requestDragAndDropPermissions(drag)
                val clip = drag.clipData ?: return false
                for (index in 0 until clip.itemCount) {
                    val url = clip.getItemAt(index).uri?.toString() ?: continue
                    if (BernFiles.accepts(url, kinds)) {
                        give(url)
                        return true
                    }
                }
                return false
            }
        }
    }
    Box(
        modifier.dragAndDropTarget(
            shouldStartDragAndDrop = { event ->
                val types = event.mimeTypes()
                val wanted = BernFiles.mimeTypes(kinds)
                types.any { type ->
                    wanted.any { it == "*/*" || it == type || (it.endsWith("/*") && type.startsWith(it.dropLast(1))) }
                }
            },
            target = target,
        ),
    ) { CompositionLocalProvider(LocalBernFlex provides null) { content() } }
}

// MARK: - Scrolling that rests on items

/// A scroll view's items, where they are, and where it stands. Items
/// report their bounds; a fling comes to rest with the item nearest the
/// anchor (the start or the center) at it, and `position` follows the item
/// there.
@Stable
class BernScrollState(val horizontal: Boolean, val center: Boolean, val anchor: Float = 0f, initialScroll: Int = 0) {
    val scroll = ScrollState(initialScroll)
    /// The visible area, in the window.
    var viewport by mutableStateOf(Rect.Zero)
    /// The scrolled content, which items are measured against.
    var content: LayoutCoordinates? = null
    /// Each item's bounds in the content, by key: they stay put while the
    /// view scrolls.
    val items = mutableStateMapOf<Any, Rect>()
    /// The largest item along the axis, which sets the margins that let the
    /// first and last item reach the center.
    var largest by mutableStateOf(0f)
    /// Set while a scroll to a set position is under way.
    var scrolling by mutableStateOf(false)
    /// Set once the view stands at its first position.
    var placed by mutableStateOf(false)
    /// The item a set position scrolled to, and how many arrivals there
    /// have been.
    var arrived by mutableStateOf<Any?>(null)
    var arrivals by mutableStateOf(0)

    private fun along(rect: Rect) = if (horizontal) rect.left else rect.top
    private fun size(rect: Rect) = if (horizontal) rect.width else rect.height
    private val length get() = if (horizontal) viewport.width else viewport.height

    fun report(key: Any, item: LayoutCoordinates) {
        val content = content?.takeIf { it.isAttached } ?: return
        if (!item.isAttached) return
        val bounds = Rect(content.localPositionOf(item, androidx.compose.ui.geometry.Offset.Zero), item.size.toSize())
        if (items[key] != bounds) {
            items[key] = bounds
            largest = items.values.maxOfOrNull(::size) ?: 0f
        }
    }

    /// A composed item no longer participates after it leaves the view.
    fun remove(key: Any) {
        if (items.remove(key) != null) {
            largest = items.values.maxOfOrNull(::size) ?: 0f
        }
    }

    /// Where an item lies in the content, along the axis.
    private fun start(bounds: Rect): Float = along(bounds)

    /// Where along an item and the view they meet: the middle when
    /// snapping to the center, else the anchor's fraction (0, the start,
    /// by default).
    private val fraction get() = if (center) 0.5f else anchor

    /// Where items not composed would be, by key, in the content: grids
    /// that compose only the rows near the view tell them.
    val estimates = mutableListOf<(Any) -> Rect?>()

    /// Whether `key`'s item has reported where it is.
    fun known(key: Any): Boolean = items.containsKey(key)

    /// The scroll offset that puts `key`'s item at the anchor.
    fun offset(key: Any): Float? = offsetAt(key, fraction)

    /// The scroll offset that puts `key`'s item at `atFraction`.
    fun offsetAt(key: Any, atFraction: Float): Float? {
        val bounds = items[key] ?: estimates.firstNotNullOfOrNull { it(key) } ?: return null
        val at = start(bounds) - (length - size(bounds)) * atFraction
        return at.coerceIn(0f, scroll.maxValue.toFloat())
    }

    /// The item nearest the anchor when the view stands at `offset`.
    fun nearest(offset: Float = scroll.value.toFloat()): Any? = items.entries.minByOrNull { (_, bounds) ->
        val anchor = start(bounds) - (length - size(bounds)) * fraction
        kotlin.math.abs(anchor - offset)
    }?.key

    /// Computes `(targetOffset, targetKey)` for paging `delta` viewports
    /// forward (`delta > 0`) or backward (`delta < 0`) across laid-out items,
    /// using `pendingTargetOffset` when a prior page animation is in flight.
    fun pageTarget(delta: Long, pendingTargetOffset: Float? = null): Pair<Float, Any>? {
        if (delta == 0L) return null
        val viewSize = length
        if (viewSize <= 0f) return null
        val maxVal = scroll.maxValue
        if (maxVal == Int.MAX_VALUE) return null
        val maxOffset = maxVal.toFloat().coerceAtLeast(0f)
        val entries = items.entries
            .map { (key, bounds) -> Triple(key, start(bounds), start(bounds) + size(bounds)) }
            .sortedBy { it.second }
        val n = entries.size
        if (n == 0) return null
        val eps = 2f
        var origin = (pendingTargetOffset ?: scroll.value.toFloat()).coerceIn(0f, maxOffset)
        var targetKey: Any? = null
        val steps = if (delta == Long.MIN_VALUE) n.toLong() else kotlin.math.abs(delta)
        if (delta > 0L) {
            var step = 0L
            while (step < steps) {
                var idx = -1
                for (i in 0 until n) {
                    if (entries[i].third - origin > viewSize + eps) {
                        idx = i
                        break
                    }
                }
                if (idx == -1) break
                val chosen = if (entries[idx].second - origin <= eps && idx + 1 < n) idx + 1 else idx
                val next = entries[chosen].second.coerceIn(0f, maxOffset)
                targetKey = entries[chosen].first
                if (kotlin.math.abs(next - origin) <= 0.001f) {
                    origin = next
                    break
                }
                origin = next
                step += 1L
            }
        } else {
            var step = 0L
            while (step < steps) {
                var cur = n
                for (i in 0 until n) {
                    if (entries[i].second - origin >= -eps) {
                        cur = i
                        break
                    }
                }
                if (cur == 0) {
                    if (origin > eps) {
                        origin = 0f
                        targetKey = entries[0].first
                    }
                    break
                }
                val anchorRight = cur - 1
                var k = anchorRight
                for (i in 0..anchorRight) {
                    val leftEdge = if (i == 0) 0f else entries[i].second
                    if (entries[anchorRight].third - leftEdge <= viewSize + eps) {
                        k = i
                        break
                    }
                }
                val next = if (k == 0) 0f else entries[k].second.coerceIn(0f, maxOffset)
                targetKey = entries[k].first
                if (kotlin.math.abs(next - origin) <= 0.001f) {
                    origin = next
                    break
                }
                origin = next
                step += 1L
            }
        }
        val key = targetKey ?: return null
        return Pair(origin, key)
    }

    fun arrive(key: Any) {
        arrived = key
        arrivals += 1
    }
}

val LocalBernScroll = compositionLocalOf<BernScrollState?> { null }

/// Where a layout is in the window, whole: `boundsInRoot` would clip it to
/// the scroll view, and an item out of view would have no size.
fun LayoutCoordinates.bernBounds(): Rect = Rect(positionInRoot(), size.toSize())

/// Comes to rest where the platform would have stopped, moved to the item
/// nearest the anchor there.
private class BernSnapFling(val state: BernScrollState, val decay: DecayAnimationSpec<Float>) : FlingBehavior {
    override suspend fun ScrollScope.performFling(initialVelocity: Float): Float {
        val start = state.scroll.value.toFloat()
        val projected = decay.calculateTargetValue(start, initialVelocity)
        val target = state.nearest(projected)?.let(state::offset) ?: projected.coerceIn(0f, state.scroll.maxValue.toFloat())
        // A snap positions this content, not the surrounding gesture chain:
        // edge stretch can consume ScrollScope deltas without moving it.
        // This runs inside the fling's existing scroll mutation.
        animate(start, target, initialVelocity) { value, _ ->
            state.scroll.dispatchRawDelta(value - state.scroll.value)
        }
        return 0f
    }
}

/// A scroll view whose items it rests on (`snap`) and whose `position`
/// follows the item at the anchor (`anchor` of the way along the view and
/// the item); setting `position` scrolls there with `motion`, and with
/// `arrival` the item gives a nudge once there. `onBrowsing` hears when the
/// person starts scrolling it, a fling included, and when it stops. `page`
/// steps forward or backward by full viewports of laid-out items.
@Composable
fun BernScroll(
    horizontal: Boolean,
    snap: String?,
    position: Any?,
    onPosition: ((Any) -> Unit)?,
    motion: BernMotion,
    arrival: BernMotion?,
    gap: Dp,
    modifier: Modifier = Modifier,
    anchor: Float? = null,
    onBrowsing: ((Boolean) -> Unit)? = null,
    page: Long? = null,
    restoreKey: String? = null,
    scrollTo: Any? = null,
    scrollKey: Any? = null,
    content: @Composable () -> Unit,
) {
    val effectiveAnchor = anchor ?: 0f
    val scrollToFraction = if (snap == "center") 0.5f else (anchor ?: 0.5f)
    val window = LocalBernWindow.current
    val state = remember(horizontal, effectiveAnchor) {
        val initial = restoreKey?.takeIf { it.isNotEmpty() }?.let { window.scrollOffsets[it] } ?: 0
        BernScrollState(horizontal, snap == "center", effectiveAnchor, initial)
    }
    if (restoreKey != null) {
        BernScrollRestoreEffect(
            state = state.scroll,
            restoreKey = restoreKey,
            hasExternalScroll = { state.scrolling },
        )
    }
    val decay = rememberSplineBasedDecay<Float>()
    val fling = remember(state, decay) { BernSnapFling(state, decay) }
    val density = LocalDensity.current
    val reduce = bernReduceMotion()
    val current by rememberUpdatedState(position)
    val reportPosition by rememberUpdatedState(onPosition)
    var reported by remember { mutableStateOf<Any?>(null) }
    var placedTarget by remember(state) { mutableStateOf<Any?>(null) }
    var lastPage by remember(state) { mutableStateOf(page) }
    var pendingPageTarget by remember(state) { mutableStateOf<Float?>(null) }
    var lastScrollKey by remember(state) { mutableStateOf(scrollKey) }
    val currentScrollTo by rememberUpdatedState(scrollTo)
    // Stand at the initial position once the view and its items are laid
    // out, without blocking indefinitely if the key is absent.
    LaunchedEffect(state) {
        snapshotFlow {
            state.viewport.width > 0f && state.scroll.maxValue != Int.MAX_VALUE &&
                (current == null || state.items.isNotEmpty())
        }.first { it }
        // The margins that center the first and last item follow the
        // measured items; let them apply before standing at the item.
        repeat(2) { androidx.compose.runtime.withFrameNanos { } }
        val target = current
        if (target != null) {
            state.scrolling = true
            try {
                if (!state.known(target)) {
                    state.offset(target)?.let { near ->
                        state.scroll.scrollTo(near.toInt())
                        repeat(3) { androidx.compose.runtime.withFrameNanos { } }
                    }
                }
                state.offset(target)?.let {
                    state.scroll.scrollTo(it.toInt())
                    placedTarget = target
                }
            } finally {
                state.scrolling = false
            }
        }
        state.placed = true
    }
    // Setting the position scrolls to its item.
    LaunchedEffect(position, state.placed) {
        if (!state.placed) return@LaunchedEffect
        val initiallyPlaced = placedTarget
        placedTarget = null
        val wanted = position ?: return@LaunchedEffect
        if (wanted == initiallyPlaced) return@LaunchedEffect
        if (wanted == reported) {
            reported = null
            return@LaunchedEffect
        }
        reported = null
        if (wanted == state.nearest()) return@LaunchedEffect
        pendingPageTarget = null
        // An item of a grid not composed yet: near where it would be first,
        // then to where it is once it is composed there.
        if (!state.known(wanted)) {
            val near = state.offset(wanted) ?: return@LaunchedEffect
            state.scroll.scrollTo(near.toInt())
            repeat(3) { androidx.compose.runtime.withFrameNanos { } }
        }
        val target = state.offset(wanted) ?: return@LaunchedEffect
        state.scrolling = true
        try {
            if (reduce) state.scroll.scrollTo(target.toInt()) else state.scroll.animateScrollTo(target.toInt(), motion.spec())
        } finally {
            state.scrolling = false
        }
        if (arrival != null) state.arrive(wanted)
    }
    // Changing `scrollKey` after mount scrolls to `scrollTo` (and nudges on arrival).
    LaunchedEffect(scrollKey) {
        if (scrollKey == lastScrollKey) return@LaunchedEffect
        lastScrollKey = scrollKey
        val wanted = currentScrollTo ?: return@LaunchedEffect
        pendingPageTarget = null
        // An item of a lazy container not composed yet: jump near its estimate,
        // then wait a few frames so it composes and reports exact bounds.
        if (!state.known(wanted)) {
            val near = state.offsetAt(wanted, scrollToFraction) ?: return@LaunchedEffect
            state.scrolling = true
            try {
                state.scroll.scrollTo(near.toInt())
                repeat(3) { androidx.compose.runtime.withFrameNanos { } }
            } finally {
                state.scrolling = false
            }
            if (state.scroll.isScrollInProgress) return@LaunchedEffect
        }
        val target = state.offsetAt(wanted, scrollToFraction) ?: return@LaunchedEffect
        state.scrolling = true
        try {
            if (reduce) {
                state.scroll.scrollTo(target.toInt())
            } else {
                state.scroll.animateScrollTo(target.toInt(), motion.spec())
            }
        } finally {
            state.scrolling = false
        }
        if (arrival != null) state.arrive(wanted)
    }
    // Incrementing or decrementing `page` pages across laid-out items.
    if (page != null) {
        LaunchedEffect(state) {
            snapshotFlow { state.scroll.isScrollInProgress && !state.scrolling }.collect { manual ->
                if (manual) pendingPageTarget = null
            }
        }
        LaunchedEffect(page) {
            val prev = lastPage
            lastPage = page
            if (prev == null || prev == page) return@LaunchedEffect
            val delta = page - prev
            val result = state.pageTarget(delta, pendingPageTarget) ?: return@LaunchedEffect
            val (targetOffset, targetKey) = result
            pendingPageTarget = targetOffset
            if (targetKey != current) {
                reportPosition?.let { report ->
                    reported = targetKey
                    report(targetKey)
                }
            }
            state.scrolling = true
            try {
                val targetPx = kotlin.math.round(targetOffset).toInt()
                if (reduce) state.scroll.scrollTo(targetPx) else state.scroll.animateScrollTo(targetPx, motion.spec())
                pendingPageTarget = null
            } finally {
                state.scrolling = false
            }
        }
    }
    // Scrolled by hand: moving, and not to a set position.
    if (onBrowsing != null) {
        val browsing by rememberUpdatedState(onBrowsing)
        LaunchedEffect(state) {
            var byHand = false
            try {
                snapshotFlow { state.scroll.isScrollInProgress && !state.scrolling }.collect { moving ->
                    if (moving != byHand) {
                        byHand = moving
                        browsing(moving)
                    }
                }
            } finally {
                if (byHand) browsing(false)
            }
        }
    }
    // The person's scroll: where nothing snaps, the position follows while
    // scrolling; with `snap`, once it rests.
    LaunchedEffect(state, snap) {
        if (snap == null) {
            snapshotFlow {
                if (state.placed && !state.scrolling) {
                    state.scroll.value
                    state.nearest()
                } else null
            }.collect { nearest ->
                if (nearest != null && nearest != current) {
                    reportPosition?.let { report ->
                        reported = nearest
                        report(nearest)
                    }
                }
            }
        } else {
            snapshotFlow { state.scroll.isScrollInProgress to state.placed }.collect { (moving, placed) ->
                if (placed && !moving && !state.scrolling) {
                    state.nearest()?.let { nearest ->
                        if (nearest != current) {
                            reportPosition?.let { report ->
                                reported = nearest
                                report(nearest)
                            }
                        }
                    }
                }
            }
        }
    }
    val margin = with(density) {
        if (state.center) ((if (horizontal) state.viewport.width else state.viewport.height) - state.largest).coerceAtLeast(0f).toDp() / 2 else 0.dp
    }
    val tail = with(density) {
        val last = state.items.values.maxByOrNull { if (horizontal) it.left else it.top }
        if (snap == "start" && last != null) {
            ((if (horizontal) state.viewport.width - last.width else state.viewport.height - last.height)).coerceAtLeast(0f).toDp()
        } else margin
    }
    // Room at the end for floating tabs over the bottom of the view.
    val barTop = LocalBernBarTop.current
    val under = with(density) {
        if (horizontal || barTop == null) 0.dp else (state.viewport.bottom - barTop.value).coerceAtLeast(0f).toDp()
    }
    val seen = remember { BernViewport() }
    val room = remember { BernScrollRoom() }
    CompositionLocalProvider(
        LocalBernScroll provides state,
        LocalBernArrival provides arrival,
        LocalBernViewport provides if (horizontal) LocalBernViewport.current else seen,
        LocalBernHorizontalViewport provides if (horizontal) seen else LocalBernHorizontalViewport.current,
        LocalBernScrollRoom provides if (horizontal) LocalBernScrollRoom.current else room,
    ) {
        Box(modifier.onGloballyPositioned { state.viewport = it.boundsInRoot(); seen.bounds = state.viewport }) {
            val flinging = if (snap != null) fling else null
            if (horizontal) {
                Row(
                    Modifier
                        .then(if (flinging != null) Modifier.horizontalScroll(state.scroll, flingBehavior = flinging) else Modifier.horizontalScroll(state.scroll))
                        .onGloballyPositioned { state.content = it }
                        .padding(PaddingValues(start = margin, end = tail)),
                    horizontalArrangement = Arrangement.spacedBy(gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) { CompositionLocalProvider(LocalBernFlex provides this) { content() } }
            } else {
                // The items are measured inside the room it keeps.
                Column(
                    Modifier
                        .fillMaxWidth()
                        .bernScrollRoom(room, state.scroll)
                        .then(if (flinging != null) Modifier.verticalScroll(state.scroll, flingBehavior = flinging) else Modifier.verticalScroll(state.scroll))
                        .bernScrollRoomContent(room)
                        .onGloballyPositioned { state.content = it }
                        .padding(PaddingValues(top = margin, bottom = tail + under)),
                    verticalArrangement = Arrangement.spacedBy(gap),
                ) { CompositionLocalProvider(LocalBernFlex provides this) { content() } }
            }
        }
    }
}

val LocalBernArrival = compositionLocalOf<BernMotion?> { null }

/// The visible part of the vertical scroll view around, in the window:
/// grids in it compose only the rows near it.
@Stable
class BernViewport {
    var bounds by mutableStateOf(Rect.Zero)
}

val LocalBernViewport = compositionLocalOf<BernViewport?> { null }
val LocalBernHorizontalViewport = compositionLocalOf<BernViewport?> { null }

/// A horizontal scroll view: its content in a row that scrolls, the part
/// in sight told to the lazy rows in it.
@Composable
fun BernScrollRow(modifier: Modifier, state: ScrollState, gap: Dp = 8.dp, content: @Composable RowScope.() -> Unit) {
    val viewport = remember { BernViewport() }
    CompositionLocalProvider(LocalBernHorizontalViewport provides viewport, LocalBernFlex provides null) {
        BernRow(
            modifier.onGloballyPositioned { viewport.bounds = it.boundsInRoot() }.horizontalScroll(state),
            gap = gap,
            content = content,
        )
    }
}

// @bern:wear-skip-start
/// A vertical scroll view: its content in a column that scrolls, the part
/// in sight told to the grids in it.
@androidx.compose.ui.UiComposable
@Composable
fun BernScrollColumn(modifier: Modifier, state: ScrollState, content: @Composable @androidx.compose.ui.UiComposable ColumnScope.() -> Unit) {
    val viewport = remember { BernViewport() }
    val room = remember { BernScrollRoom() }
    CompositionLocalProvider(LocalBernViewport provides viewport, LocalBernScrollRoom provides room, LocalBernFlex provides null) {
        Column(
            modifier.onGloballyPositioned { viewport.bounds = it.boundsInRoot() }
                .bernScrollRoom(room, state)
                .bernVerticalScroll(state)
                .bernScrollRoomContent(room),
        ) { content() }
    }
}

// @bern:wear-skip-end

/// The room a vertical scroll view keeps around what it scrolls. While a
/// canvas that bleeds is in it, the view reaches past each edge of the
/// safe area its place reaches at the top and the sides, to the window's
/// edge, under the status bar, and keeps that much room around what it
/// scrolls, which stays where it was. A canvas at the very top of the
/// content fills the room above it.
@Stable
class BernScrollRoom {
    internal var bleeding by mutableIntStateOf(0)
    internal var place by mutableStateOf(BernReach.None)
    /// What the view scrolls, inside the room.
    internal var content: LayoutCoordinates? = null
    internal val reach: BernReach get() = if (bleeding > 0) place.copy(bottom = 0f) else BernReach.None
    /// The room kept above what the view scrolls, in pixels.
    val top: Float get() = reach.top
}

/// The vertical scroll view around, for the canvases that bleed in it.
val LocalBernScrollRoom = compositionLocalOf<BernScrollRoom?> { null }

/// A vertical scroll view takes the room `room` keeps. What scrolls up
/// under the status bar fades there once the content has scrolled, so the
/// time and the icons stay legible: Android's status bar protection, the
/// window's background fading out just below the bar. An unscrolled page
/// keeps its header there, and the room what bleeds fills.
@Composable
fun Modifier.bernScrollRoom(room: BernScrollRoom, state: ScrollState): Modifier {
    val safe = LocalBernSafeArea.current ?: return this
    val density = LocalDensity.current
    val slack = with(density) { 0.5.dp.toPx() }
    val statusBar = WindowInsets.statusBars.getTop(density)
    val background = MaterialTheme.colorScheme.background
    val scrolled by remember(state) { derivedStateOf { state.value > 0 } }
    val shownState = animateFloatAsState(if (scrolled) 1f else 0f, tween(200), label = "protection")
    return onGloballyPositioned { room.place = safe.reach(it, slack) }
        .layout { measurable, constraints ->
            val reach = room.reach
            val left = reach.left.roundToInt()
            val top = reach.top.roundToInt()
            val across = left + reach.right.roundToInt()
            val placeable = measurable.measure(
                Constraints(
                    minWidth = constraints.minWidth + across,
                    maxWidth = if (constraints.hasBoundedWidth) constraints.maxWidth + across else Constraints.Infinity,
                    minHeight = constraints.minHeight + top,
                    maxHeight = if (constraints.hasBoundedHeight) constraints.maxHeight + top else Constraints.Infinity,
                ),
            )
            layout((placeable.width - across).coerceAtLeast(0), (placeable.height - top).coerceAtLeast(0)) {
                placeable.place(-left, -top)
            }
        }
        .drawWithContent {
            drawContent()
            val shown = shownState.value
            if (room.top > 0f && statusBar > 0 && shown > 0f) {
                val end = statusBar * 1.2f
                drawRect(
                    androidx.compose.ui.graphics.Brush.verticalGradient(
                        listOf(background, background.copy(alpha = 0.8f), Color.Transparent),
                        startY = 0f,
                        endY = end,
                    ),
                    size = androidx.compose.ui.geometry.Size(size.width, end),
                    alpha = shown,
                )
            }
        }
}

/// What a vertical scroll view scrolls, inside the room it keeps.
fun Modifier.bernScrollRoomContent(room: BernScrollRoom): Modifier =
    layout { measurable, constraints ->
        val reach = room.reach
        val left = reach.left.roundToInt()
        val top = reach.top.roundToInt()
        val across = left + reach.right.roundToInt()
        val placeable = measurable.measure(constraints.offset(horizontal = -across, vertical = -top))
        layout(constraints.constrainWidth(placeable.width + across), constraints.constrainHeight(placeable.height + top)) {
            placeable.place(left, top)
        }
    }.onPlaced { room.content = it }

/// Slot reuse policy for `BernLazyGrid` and `BernLazyRow`: retains a bounded
/// pool of offscreen deactivated subcompositions matched by content type so
/// scrolling reuses existing node trees instead of destroying and rebuilding
/// them, and drops all retained slots when the page is hidden.
internal class BernSlotReusePolicy(
    private val maxRetained: () -> Int,
    private val contentTypeOf: (Any?) -> Any? = { null },
) : SubcomposeSlotReusePolicy {
    override fun getSlotsToRetain(slotIds: SubcomposeSlotReusePolicy.SlotIdsSet) {
        val limit = maxRetained().coerceAtLeast(0)
        if (limit == 0) {
            slotIds.clear()
            return
        }
        if (slotIds.size <= limit) return
        val iterator = slotIds.iterator()
        var kept = 0
        while (iterator.hasNext()) {
            iterator.next()
            if (kept < limit) {
                kept++
            } else {
                iterator.remove()
            }
        }
    }

    override fun areCompatible(slotId: Any?, reusableSlotId: Any?): Boolean =
        contentTypeOf(slotId) == contentTypeOf(reusableSlotId)
}

/// Where a lazy grid's rows are, kept from its last layout for the
/// estimates a scroll view's position asks for.
private class BernLazyGeometry {
    var coordinates: LayoutCoordinates? = null
    var keys: List<Any> = emptyList()
    var starts: IntArray = IntArray(1)
    var columns = 1
    var cell = 0
    var spacing = 0
    var rowSpacing = 0
    var top = Float.NaN
    var hasMeasured = false
    var composedFromRow = 0
    var composedToRow = 0
    var composedTopPx = 0f
    var composedBottomPx = 0f
    var totalRows = 0
    var needsMore = false
}

/// A grid of keyed items that, in a vertical scroll view, composes only the
/// rows near what is in sight (`[-0.15, +1.10]` of the viewport), reuses
/// scrolled-out slots via `BernSlotReusePolicy`, time-slices first-frame
/// subcomposition to 6-8 items, and releases slots when hidden by KeepAlive.
@Composable
fun <T> BernLazyGrid(
    items: List<T>,
    key: (T) -> Any,
    minWidth: Dp,
    gap: Dp,
    rowGap: Dp? = null,
    cellRatio: Float? = null,
    cellExtra: Dp = 0.dp,
    align: Alignment.Horizontal? = null,
    modifier: Modifier = Modifier,
    contentType: ((T) -> Any?)? = null,
    item: @Composable (T) -> Unit,
) {
    val viewport = LocalBernViewport.current
    val scroll = LocalBernScroll.current
    val pageVisible = LocalBernPageVisible.current
    val constrained = BernHost.lowRam || bernReduceMotion()
    val leadingBuffer = 0.15f
    val trailingBuffer = 0.10f
    val leadingMargin = 0.05f
    val trailingMargin = 0.04f
    val initialBatch = if (constrained) 6 else 8
    val keys = remember(items) { items.map(key) }
    var windowVersion by remember { mutableIntStateOf(0) }
    var composedBudget by remember { mutableIntStateOf(initialBatch) }
    val geometry = remember { BernLazyGeometry() }
    val slotTypes = remember { HashMap<Any, Any?>() }
    val visibleRef = rememberUpdatedState(pageVisible)
    val subcomposeState = remember {
        SubcomposeLayoutState(
            BernSlotReusePolicy(
                maxRetained = {
                    if (!visibleRef.value) 0 else maxOf(6, geometry.columns * 2)
                },
                contentTypeOf = { slotId -> slotTypes[slotId] },
            )
        )
    }
    // Heights of composed items by key, at the width they were measured
    // at; the guess for the rest.
    val heights = remember { HashMap<Any, Int>() }
    val guess = remember { intArrayOf(0, -1) }
    // Each item's content, kept while its value stays, so scrolling does
    // not compose items again.
    val contents = remember { HashMap<Any, Pair<T, @Composable () -> Unit>>() }
    LaunchedEffect(pageVisible) {
        if (!pageVisible) {
            contents.clear()
            composedBudget = initialBatch
            windowVersion++
        } else {
            composedBudget = initialBatch
            windowVersion++
        }
    }
    LaunchedEffect(windowVersion, items.size, pageVisible) {
        if (pageVisible && geometry.needsMore) {
            withFrameNanos { }
            composedBudget = if (composedBudget >= items.size) Int.MAX_VALUE else composedBudget + initialBatch
            windowVersion++
        }
    }
    DisposableEffect(scroll) {
        val estimate: (Any) -> Rect? = estimate@{ wanted ->
            val content = scroll?.content?.takeIf { it.isAttached } ?: return@estimate null
            val grid = geometry.coordinates?.takeIf { it.isAttached } ?: return@estimate null
            val at = geometry.keys.indexOf(wanted).takeIf { it >= 0 } ?: return@estimate null
            val row = at / geometry.columns
            val column = at % geometry.columns
            val origin = content.localPositionOf(grid, Offset.Zero)
            val y = geometry.starts.getOrElse(row) { 0 }.toFloat()
            val height = (geometry.starts.getOrElse(row + 1) { 0 } - geometry.rowSpacing - geometry.starts.getOrElse(row) { 0 }).coerceAtLeast(0)
            Rect(Offset(origin.x + column * (geometry.cell + geometry.spacing), origin.y + y), androidx.compose.ui.geometry.Size(geometry.cell.toFloat(), height.toFloat()))
        }
        scroll?.estimates?.add(estimate)
        onDispose { scroll?.estimates?.remove(estimate) }
    }
    SubcomposeLayout(
        state = subcomposeState,
        modifier = modifier.fillMaxWidth().onGloballyPositioned { coords ->
            geometry.coordinates = coords
            val newTop = coords.positionInRoot().y
            geometry.top = newTop
            if (!pageVisible || geometry.needsMore) return@onGloballyPositioned
            val view = viewport?.bounds ?: return@onGloballyPositioned
            val viewHeight = view.height
            if (viewHeight <= 0f || !newTop.isFinite()) return@onGloballyPositioned
            if (!geometry.hasMeasured) {
                windowVersion++
                return@onGloballyPositioned
            }
            if (geometry.totalRows <= 0) return@onGloballyPositioned
            val visibleTop = view.top - newTop
            val visibleBottom = view.bottom - newTop
            val needEarlier = geometry.composedFromRow > 0 && visibleTop < geometry.composedTopPx + viewHeight * leadingMargin
            val needLater = geometry.composedToRow < geometry.totalRows && visibleBottom > geometry.composedBottomPx - viewHeight * trailingMargin
            if (needEarlier || needLater) {
                windowVersion++
            }
        },
    ) { constraints ->
        // Read discrete window version so SubcomposeLayout remeasures only
        // when crossing hysteresis bounds (not on every pixel scrolled).
        @Suppress("UNUSED_EXPRESSION")
        windowVersion
        val spacing = gap.roundToPx()
        val rowSpacing = rowGap?.roundToPx() ?: spacing
        val width = constraints.maxWidth
        // Another width wraps text otherwise: heights are measured again.
        if (width != guess[1]) {
            guess[1] = width
            guess[0] = 0
            heights.clear()
        }
        val columns = maxOf(1, (width + spacing) / (minWidth.roundToPx() + spacing))
        val cell = maxOf(0, (width - spacing * (columns - 1)) / columns)
        val fixed = cellRatio?.takeIf { it > 0f }?.let { (cell / it + cellExtra.toPx()).toInt() }
        val count = items.size
        val rows = (count + columns - 1) / columns
        val starts = IntArray(rows + 1)
        val lay = {
            var at = 0
            for (row in 0 until rows) {
                starts[row] = at
                var tallest = fixed ?: 0
                if (fixed == null) {
                    for (i in row * columns until minOf(count, (row + 1) * columns)) {
                        tallest = maxOf(tallest, heights[keys[i]] ?: guess[0])
                    }
                }
                at += tallest + rowSpacing
            }
            starts[rows] = at
        }
        lay()
        // The first row whose bottom is below `y`.
        fun rowAt(y: Float): Int {
            var low = 0
            var high = rows
            while (low < high) {
                val mid = (low + high) / 2
                if (starts[mid + 1] - rowSpacing <= y) low = mid + 1 else high = mid
            }
            return low
        }
        val known = fixed != null || guess[0] > 0
        val view = viewport?.bounds
        val currentTop = geometry.top
        val hasViewport = viewport != null && !currentTop.isNaN() && view != null && view.height > 0f
        val hasWindow = hasViewport && known
        val batchRows = (initialBatch + columns - 1) / columns
        val measuredZeroRows = if (hasViewport && !known) {
            var r = 0
            while (r < rows) {
                var allZero = true
                for (i in r * columns until minOf(count, (r + 1) * columns)) {
                    val h = heights[keys[i]]
                    if (h == null || h > 0) {
                        allZero = false
                        break
                    }
                }
                if (!allZero) break
                r++
            }
            r
        } else {
            0
        }
        val (from, targetTo) = when {
            !pageVisible -> 0 to 0
            viewport == null -> 0 to rows
            !hasWindow -> 0 to minOf(rows, measuredZeroRows + batchRows)
            else -> {
                val start = view!!.top - currentTop - view.height * leadingBuffer
                val end = view.bottom - currentTop + view.height * trailingBuffer
                val first = rowAt(maxOf(0f, start)).coerceAtMost(rows)
                first to maxOf(first, minOf(rows, rowAt(maxOf(0f, end)) + 1))
            }
        }
        val startIndex = from * columns
        val targetEndIndex = minOf(count, targetTo * columns)
        val endIndex = if (pageVisible && composedBudget < Int.MAX_VALUE) {
            minOf(targetEndIndex, startIndex + composedBudget)
        } else {
            targetEndIndex
        }
        val to = if (endIndex <= startIndex) from else minOf(rows, (endIndex + columns - 1) / columns)
        geometry.needsMore = pageVisible && endIndex < targetEndIndex
        val composed = ArrayList<Pair<Int, List<Placeable>>>((endIndex - startIndex).coerceAtLeast(0))
        for (i in startIndex until endIndex) {
            val id = keys[i]
            val value = items[i]
            if (contentType != null) slotTypes[id] = contentType(value)
            val content = contents[id]?.takeIf { it.first == value }?.second ?: run {
                val made: @Composable () -> Unit = { item(value) }
                contents[id] = value to made
                made
            }
            val placeables = subcompose(id, content).map {
                it.measure(Constraints(minWidth = if (align == null) cell else 0, maxWidth = cell, minHeight = 0, maxHeight = Constraints.Infinity))
            }
            val height = placeables.maxOfOrNull { it.height } ?: 0
            heights[id] = height
            if (guess[0] == 0 && height > 0) guess[0] = height
            composed.add(i to placeables)
        }
        if (pageVisible && hasViewport && fixed == null && guess[0] == 0 && endIndex < count) {
            geometry.needsMore = true
        }
        // Items no longer here leave the content kept for them.
        if (contents.size > count || slotTypes.size > count) {
            val activeKeys = keys.toHashSet()
            if (contents.size > count) contents.keys.retainAll(activeKeys)
            if (slotTypes.size > count) slotTypes.keys.retainAll(activeKeys)
        }
        lay()
        val total = if (rows > 0) starts[rows] - rowSpacing else 0
        geometry.keys = keys
        geometry.starts = starts
        geometry.columns = columns
        geometry.cell = cell
        geometry.spacing = spacing
        geometry.rowSpacing = rowSpacing
        geometry.totalRows = rows
        geometry.composedFromRow = from
        geometry.composedToRow = to
        geometry.composedTopPx = if (from < rows) starts[from].toFloat() else total.toFloat()
        geometry.composedBottomPx = if (to > 0) (starts[to] - rowSpacing).coerceAtLeast(0).toFloat() else 0f
        geometry.hasMeasured = !pageVisible || rows == 0 || viewport == null || hasWindow ||
            (from == 0 && to == rows && !currentTop.isNaN() && view != null && view.height > 0f)
        layout(width, total) {
            for ((i, placeables) in composed) {
                val x = (i % columns) * (cell + spacing)
                val y = starts[i / columns]
                for (placeable in placeables) {
                    val across = align?.align(placeable.width, cell, layoutDirection) ?: 0
                    placeable.place(x + across, y)
                }
            }
        }
    }
}

private class BernLazyRowGeometry {
    var coordinates: LayoutCoordinates? = null
    var keys: List<Any> = emptyList()
    var starts: IntArray = IntArray(1)
    var spacing = 0
    var height = 0
    var left = Float.NaN
    var hasMeasured = false
    var composedFrom = 0
    var composedTo = 0
    var composedLeftPx = 0f
    var composedRightPx = 0f
    var totalItems = 0
    var needsMore = false
}

/// A row of keyed items that, in a horizontal scroll view, composes only the
/// items near what is in sight (`[-0.15, +1.10]` of the viewport), reuses
/// scrolled-out slots via `BernSlotReusePolicy`, caps first-frame synchronous
/// subcomposition, and releases slots when hidden by KeepAlive.
@Composable
fun <T> BernLazyRow(
    items: List<T>,
    key: (T) -> Any,
    gap: Dp,
    verticalAlignment: Alignment.Vertical = Alignment.CenterVertically,
    modifier: Modifier = Modifier,
    contentType: ((T) -> Any?)? = null,
    item: @Composable (T) -> Unit,
) {
    val viewport = LocalBernHorizontalViewport.current
    val scroll = LocalBernScroll.current
    val pageVisible = LocalBernPageVisible.current
    val constrained = BernHost.lowRam || bernReduceMotion()
    val leadingBuffer = 0.15f
    val trailingBuffer = 0.10f
    val leadingMargin = 0.05f
    val trailingMargin = 0.04f
    val initialBatch = if (constrained) 4 else 6
    val keys = remember(items) { items.map(key) }
    var windowVersion by remember { mutableIntStateOf(0) }
    var composedBudget by remember { mutableIntStateOf(initialBatch) }
    val geometry = remember { BernLazyRowGeometry() }
    val slotTypes = remember { HashMap<Any, Any?>() }
    val visibleRef = rememberUpdatedState(pageVisible)
    val subcomposeState = remember {
        SubcomposeLayoutState(
            BernSlotReusePolicy(
                maxRetained = { if (!visibleRef.value) 0 else 4 },
                contentTypeOf = { slotId -> slotTypes[slotId] },
            )
        )
    }
    val widths = remember { HashMap<Any, Int>() }
    val heights = remember { HashMap<Any, Int>() }
    val guess = remember { intArrayOf(0, 0, -1) }
    val contents = remember { HashMap<Any, Pair<T, @Composable () -> Unit>>() }
    LaunchedEffect(pageVisible) {
        if (!pageVisible) {
            contents.clear()
            composedBudget = initialBatch
            windowVersion++
        } else {
            composedBudget = initialBatch
            windowVersion++
        }
    }
    LaunchedEffect(windowVersion, items.size, pageVisible) {
        if (pageVisible && geometry.needsMore) {
            withFrameNanos { }
            composedBudget = if (composedBudget >= items.size) Int.MAX_VALUE else composedBudget + initialBatch
            windowVersion++
        }
    }
    DisposableEffect(scroll) {
        val estimate: (Any) -> Rect? = estimate@{ wanted ->
            val content = scroll?.content?.takeIf { it.isAttached } ?: return@estimate null
            val row = geometry.coordinates?.takeIf { it.isAttached } ?: return@estimate null
            val at = geometry.keys.indexOf(wanted).takeIf { it >= 0 } ?: return@estimate null
            val origin = content.localPositionOf(row, Offset.Zero)
            val x = geometry.starts.getOrElse(at) { 0 }.toFloat()
            val width = (geometry.starts.getOrElse(at + 1) { 0 } - geometry.spacing - geometry.starts.getOrElse(at) { 0 }).coerceAtLeast(0)
            Rect(Offset(origin.x + x, origin.y), androidx.compose.ui.geometry.Size(width.toFloat(), geometry.height.toFloat()))
        }
        scroll?.estimates?.add(estimate)
        onDispose { scroll?.estimates?.remove(estimate) }
    }
    SubcomposeLayout(
        state = subcomposeState,
        modifier = modifier.onGloballyPositioned { coords ->
            geometry.coordinates = coords
            val newLeft = coords.positionInRoot().x
            geometry.left = newLeft
            if (!pageVisible || geometry.needsMore) return@onGloballyPositioned
            val view = viewport?.bounds ?: return@onGloballyPositioned
            val viewWidth = view.width
            if (viewWidth <= 0f || !newLeft.isFinite()) return@onGloballyPositioned
            if (!geometry.hasMeasured) {
                windowVersion++
                return@onGloballyPositioned
            }
            if (geometry.totalItems <= 0) return@onGloballyPositioned
            val visibleLeft = view.left - newLeft
            val visibleRight = view.right - newLeft
            val needEarlier = geometry.composedFrom > 0 && visibleLeft < geometry.composedLeftPx + viewWidth * leadingMargin
            val needLater = geometry.composedTo < geometry.totalItems && visibleRight > geometry.composedRightPx - viewWidth * trailingMargin
            if (needEarlier || needLater) {
                windowVersion++
            }
        },
    ) { constraints ->
        @Suppress("UNUSED_EXPRESSION")
        windowVersion
        val spacing = gap.roundToPx()
        val count = items.size
        if (count == 0) {
            geometry.keys = emptyList()
            geometry.starts = IntArray(1)
            geometry.spacing = spacing
            geometry.height = 0
            geometry.totalItems = 0
            geometry.composedFrom = 0
            geometry.composedTo = 0
            geometry.composedLeftPx = 0f
            geometry.composedRightPx = 0f
            geometry.hasMeasured = true
            geometry.needsMore = false
            return@SubcomposeLayout layout(constraints.constrainWidth(0), constraints.constrainHeight(0)) {}
        }
        if (constraints.maxHeight != guess[2]) {
            guess[2] = constraints.maxHeight
            guess[0] = 0
            guess[1] = 0
            widths.clear()
            heights.clear()
        }
        val starts = IntArray(count + 1)
        val lay = {
            var at = 0
            for (i in 0 until count) {
                starts[i] = at
                at += (widths[keys[i]] ?: guess[0]) + spacing
            }
            starts[count] = at
        }
        lay()
        fun itemAt(x: Float): Int {
            var low = 0
            var high = count
            while (low < high) {
                val mid = (low + high) / 2
                if (starts[mid + 1] - spacing <= x) low = mid + 1 else high = mid
            }
            return low
        }
        val view = viewport?.bounds
        val currentLeft = geometry.left
        val hasViewport = viewport != null && !currentLeft.isNaN() && view != null && view.width > 0f
        val hasWindow = hasViewport && guess[0] > 0
        val measuredZeroItems = if (hasViewport && guess[0] <= 0) {
            var i = 0
            while (i < count) {
                val w = widths[keys[i]]
                if (w == null || w > 0) break
                i++
            }
            i
        } else {
            0
        }
        val (from, targetTo) = when {
            !pageVisible -> 0 to 0
            viewport == null -> 0 to count
            !hasWindow -> 0 to minOf(count, measuredZeroItems + initialBatch)
            else -> {
                val start = view!!.left - currentLeft - view.width * leadingBuffer
                val end = view.right - currentLeft + view.width * trailingBuffer
                val first = itemAt(maxOf(0f, start)).coerceAtMost(count)
                first to maxOf(first, minOf(count, itemAt(maxOf(0f, end)) + 1))
            }
        }
        val to = if (pageVisible && composedBudget < Int.MAX_VALUE) {
            minOf(targetTo, from + composedBudget)
        } else {
            targetTo
        }
        geometry.needsMore = pageVisible && to < targetTo
        val childConstraints = Constraints(
            minWidth = 0,
            maxWidth = Constraints.Infinity,
            minHeight = 0,
            maxHeight = constraints.maxHeight,
        )
        val composed = ArrayList<Pair<Int, List<Placeable>>>((to - from).coerceAtLeast(0))
        var composedHeight = guess[1]
        for (i in from until to) {
            val id = keys[i]
            val value = items[i]
            if (contentType != null) slotTypes[id] = contentType(value)
            val content = contents[id]?.takeIf { it.first == value }?.second ?: run {
                val made: @Composable () -> Unit = { item(value) }
                contents[id] = value to made
                made
            }
            val placeables = subcompose(id, content).map { it.measure(childConstraints) }
            val w = placeables.maxOfOrNull { it.width } ?: 0
            val h = placeables.maxOfOrNull { it.height } ?: 0
            widths[id] = w
            heights[id] = h
            if (guess[0] == 0 && w > 0) guess[0] = w
            if (guess[1] == 0 && h > 0) guess[1] = h
            if (h > composedHeight) composedHeight = h
            composed.add(i to placeables)
        }
        if (pageVisible && hasViewport && guess[0] == 0 && to < count) {
            geometry.needsMore = true
        }
        if (contents.size > count || slotTypes.size > count) {
            val activeKeys = keys.toHashSet()
            if (contents.size > count) contents.keys.retainAll(activeKeys)
            if (slotTypes.size > count) slotTypes.keys.retainAll(activeKeys)
        }
        lay()
        val rawTotalWidth = (starts[count] - spacing).coerceAtLeast(0)
        val totalWidth = constraints.constrainWidth(rawTotalWidth)
        val totalHeight = constraints.constrainHeight(composedHeight)
        geometry.keys = keys
        geometry.starts = starts
        geometry.spacing = spacing
        geometry.height = totalHeight
        geometry.totalItems = count
        geometry.composedFrom = from
        geometry.composedTo = to
        geometry.composedLeftPx = if (from < count) starts[from].toFloat() else rawTotalWidth.toFloat()
        geometry.composedRightPx = if (to > 0) (starts[to] - spacing).coerceAtLeast(0).toFloat() else 0f
        geometry.hasMeasured = !pageVisible || viewport == null || hasWindow ||
            (from == 0 && to == count && !currentLeft.isNaN() && view != null && view.width > 0f)
        layout(totalWidth, totalHeight) {
            for ((i, placeables) in composed) {
                val x = starts[i]
                for (placeable in placeables) {
                    val y = verticalAlignment.align(placeable.height, totalHeight)
                    placeable.placeRelative(x, y)
                }
            }
        }
    }
}

/// A vertical scroll with room at its end for floating tabs over its
/// bottom, so its last views scroll clear of them. Reads are deferred to the
/// layout phase so bar-height changes never recompose scroll children.
@Composable
fun Modifier.bernVerticalScroll(state: ScrollState): Modifier {
    val barTop = LocalBernBarTop.current ?: return verticalScroll(state)
    val bottom = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    return onGloballyPositioned { bottom.floatValue = it.boundsInRoot().bottom }
        .verticalScroll(state)
        .layout { measurable, constraints ->
            val extra = (bottom.floatValue - barTop.value).coerceAtLeast(0f).roundToInt()
            val placeable = measurable.measure(constraints)
            layout(placeable.width, constraints.constrainHeight(placeable.height + extra)) {
                placeable.placeRelative(0, 0)
            }
        }
}

/// A keyed item of a scroll view that rests on items or follows a
/// position: it reports where it is, and nudges when a set position
/// arrives at it.
@Composable
fun Modifier.bernScrollItem(key: Any): Modifier {
    val state = LocalBernScroll.current ?: return this
    DisposableEffect(state, key) {
        onDispose { state.remove(key) }
    }
    val arrival = LocalBernArrival.current
    val scale = remember { Animatable(1f) }
    val reduce = bernReduceMotion()
    if (arrival != null) {
        LaunchedEffect(state.arrivals) {
            if (state.arrivals > 0 && state.arrived == key && !reduce) {
                scale.animateTo(1.06f, tween(80))
                scale.animateTo(1f, arrival.spec())
            }
        }
    }
    return onGloballyPositioned { state.report(key, it) }
        .graphicsLayer {
            scaleX = scale.value
            scaleY = scale.value
        }
}

/// Follows scrolling: `scale` at the center of the scroll view around it,
/// 1 at its edges, growing from the point `originX`, `originY` of the
/// element; `opacity` at its edges, 1 at the center. Drawn each frame
/// without composing again; still with reduced motion.
@Composable
fun Modifier.bernScrollEffect(scale: Float, opacity: Float, originX: Float = 0.5f, originY: Float = 0.5f): Modifier {
    val state = LocalBernScroll.current ?: return this
    if (bernReduceMotion()) return this
    var bounds by remember { mutableStateOf(Rect.Zero) }
    return onGloballyPositioned { bounds = it.bernBounds() }
        .graphicsLayer {
            val viewport = state.viewport
            val horizontal = state.horizontal
            val reach = (if (horizontal) viewport.width + bounds.width else viewport.height + bounds.height) / 2
            val distance = if (horizontal) bounds.center.x - viewport.center.x else bounds.center.y - viewport.center.y
            val near = if (reach > 0f) 1f - (kotlin.math.abs(distance) / reach).coerceIn(0f, 1f) else 1f
            val factor = 1f + (scale - 1f) * near
            transformOrigin = TransformOrigin(originX, originY)
            scaleX = factor
            scaleY = factor
            alpha = opacity + (1f - opacity) * near
        }
}

// MARK: - Glow

/// Where an element that glows is in its window, and where the pointer
/// last lit it.
private class BernGlowPlace {
    var origin by mutableStateOf(Offset.Zero)
    var size by mutableStateOf(androidx.compose.ui.unit.IntSize.Zero)
    var last = Offset.Zero

    /// The pointer at `at` (window coordinates) in the element, if it is
    /// over it.
    fun local(at: Offset?): Offset? {
        if (at == null) return null
        val point = at - origin
        val inside = point.x >= 0f && point.y >= 0f && point.x < size.width && point.y < size.height
        return if (inside) point else null
    }
}

/// `glow`: a white light follows the pointer over the element, `radius`
/// times its shorter side, `opacity` at the centre, a fifth of that at 55%
/// of the radius, none at the radius; it adds to what the element draws,
/// inside `corner`, and fades in and out in 0.18 s. The pointer is read
/// only while drawing, so a moving pointer recomposes nothing.
@Composable
fun Modifier.bernGlow(radius: Float, opacity: Float, corner: Float): Modifier {
    if (BernHost.television || bernReduceMotion()) return this
    val pointer = LocalBernPointer.current ?: return this
    val place = remember { BernGlowPlace() }
    val shown = remember { androidx.compose.animation.core.Animatable(0f) }
    LaunchedEffect(pointer) {
        androidx.compose.runtime.snapshotFlow { place.local(pointer.at) != null }.collect { lit ->
            shown.animateTo(if (lit) 1f else 0f, androidx.compose.animation.core.tween(180))
        }
    }
    return onGloballyPositioned {
        place.origin = it.localToWindow(Offset.Zero)
        place.size = it.size
    }.drawWithContent {
        drawContent()
        val strength = shown.value
        if (strength <= 0f) return@drawWithContent
        place.local(pointer.at)?.let { place.last = it }
        val white = androidx.compose.ui.graphics.Color.White
        val light = androidx.compose.ui.graphics.Brush.radialGradient(
            0f to white.copy(alpha = opacity * strength),
            0.55f to white.copy(alpha = opacity * 0.2f * strength),
            1f to white.copy(alpha = 0f),
            center = place.last,
            radius = size.minDimension * radius,
        )
        val shape = androidx.compose.ui.graphics.Path().apply {
            addRoundRect(androidx.compose.ui.geometry.RoundRect(
                androidx.compose.ui.geometry.Rect(Offset.Zero, size),
                androidx.compose.ui.geometry.CornerRadius(corner.dp.toPx()),
            ))
        }
        clipPath(shape) { drawRect(light, blendMode = androidx.compose.ui.graphics.BlendMode.Plus) }
    }
}

/// `blur`: the element's picture blurred with `radius`, kept inside its
/// bounds and `corner`. Android draws blur from 12 (API 31) on; before
/// that the element stays sharp.
fun Modifier.bernBlur(radius: Dp, corner: Float): Modifier =
    if (radius <= 0.01.dp) this
    else clip(androidx.compose.foundation.shape.RoundedCornerShape(corner.dp))
        .blur(radius, androidx.compose.ui.draw.BlurredEdgeTreatment.Unbounded)

// MARK: - Spinning

/// `spin`: while `on` holds the element turns about its center, one turn
/// every `period` seconds, counterclockwise below zero; it stops where it
/// is, and stays still with reduced motion. The turn is read only while
/// drawing, so spinning recomposes nothing.
@Composable
fun Modifier.bernSpin(on: Boolean, period: Double): Modifier {
    var turn by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val turning = on && !bernReduceMotion() && LocalBernPageVisible.current
    LaunchedEffect(turning, period) {
        if (!turning) return@LaunchedEffect
        var last = androidx.compose.runtime.withFrameNanos { it }
        while (true) {
            androidx.compose.runtime.withFrameNanos { now ->
                turn = ((turn + (now - last) / 1e9 / period) % 1.0).toFloat()
                last = now
            }
        }
    }
    return graphicsLayer { rotationZ = turn * 360f }
}

// MARK: - Nudges

/// A short nudge each time `on` turns true: to `size` of its size, then
/// back with `motion`; still with reduced motion.
@Composable
fun Modifier.bernNudge(on: Boolean, motion: BernMotion, size: Float = 1.06f): Modifier {
    val scale = remember { Animatable(1f) }
    val reduce = bernReduceMotion()
    var before by remember { mutableStateOf(on) }
    LaunchedEffect(on) {
        if (on && !before && !reduce) {
            scale.animateTo(size, tween(80))
            scale.animateTo(1f, motion.spec())
        }
        before = on
    }
    return graphicsLayer {
        scaleX = scale.value
        scaleY = scale.value
    }
}

/// A nudge each time `key` changes (`nudge_key`), as [bernNudge]. `key` is
/// read apart from composition: what changes it leaves the page around it be.
@Composable
fun Modifier.bernNudgeKey(key: () -> Any?, motion: BernMotion, size: Float = 1.06f): Modifier {
    val scale = remember { Animatable(1f) }
    val reduce = bernReduceMotion()
    val current = rememberUpdatedState(key)
    LaunchedEffect(reduce) {
        var before = current.value()
        snapshotFlow { current.value() }.collect { now ->
            if (now != before && !reduce) {
                before = now
                launch {
                    scale.animateTo(size, tween(80))
                    scale.animateTo(1f, motion.spec())
                }
            }
            before = now
        }
    }
    return graphicsLayer {
        scaleX = scale.value
        scaleY = scale.value
    }
}

// MARK: - Idle areas

/// `idle_area`: while it is on screen, a mouse lets the window rest only
/// over it (or another area), after `seconds`. Hovering follows Compose's
/// own hit testing, so a control standing over the area takes the mouse
/// off it; touch and pens do not hover it.
@Composable
fun Modifier.bernIdleArea(seconds: Double): Modifier {
    val window = LocalBernWindow.current
    val key = remember { Any() }
    DisposableEffect(window, seconds) {
        window.idleAreas[key] = seconds
        onDispose {
            window.idleAreas.remove(key)
            window.idleAreasHovered.remove(key)
        }
    }
    return pointerInput(window, seconds) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                val mouse = event.changes.any { it.type == PointerType.Mouse }
                when (event.type) {
                    PointerEventType.Enter, PointerEventType.Move ->
                        if (mouse && window.idleAreasHovered[key] != seconds) window.idleAreasHovered[key] = seconds
                    PointerEventType.Exit -> window.idleAreasHovered.remove(key)
                }
            }
        }
    }
}

/// `cursor_hidden`: while true, hides the pointer cursor over the element
/// and its descendants. On Android API 24+ applies the platform `TYPE_NULL`
/// pointer icon via `pointerHoverIcon`; older API levels leave the modifier
/// unchanged.
@Composable
fun Modifier.bernCursorHidden(hidden: Boolean): Modifier {
    if (!hidden || Build.VERSION.SDK_INT < Build.VERSION_CODES.N) return this
    val context = LocalContext.current
    val nullIcon = remember(context) {
        androidx.compose.ui.input.pointer.PointerIcon(
            android.view.PointerIcon.getSystemIcon(
                context,
                android.view.PointerIcon.TYPE_NULL,
            )
        )
    }
    return this.pointerHoverIcon(nullIcon, overrideDescendants = true)
}

// MARK: - Gestures bound to values

/// Pinching the content scales `value` within `min` and `max`; `commit`
/// runs when the fingers lift. Assistive technologies adjust it directly.
@Composable
fun BernPinch(
    label: String,
    value: Double,
    onValue: (Double) -> Unit,
    min: Double,
    max: Double,
    commit: () -> Unit,
    content: @Composable () -> Unit,
) {
    val current by rememberUpdatedState(value)
    Box(
        Modifier
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(value.toFloat(), min.toFloat()..max.toFloat())
                setProgress { target ->
                    onValue(target.toDouble().coerceIn(min, max))
                    commit()
                    true
                }
            }
            .pointerInput(min, max) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    var start: Double? = null
                    var zoom = 1f
                    do {
                        val event = awaitPointerEvent()
                        if (event.changes.count { it.pressed } >= 2) {
                            if (start == null) start = current
                            zoom *= event.calculateZoom()
                            onValue((start * zoom).coerceIn(min, max))
                            event.changes.forEach { if (it.positionChanged()) it.consume() }
                        }
                    } while (event.changes.any { it.pressed })
                    if (start != null) commit()
                }
            },
    ) { content() }
}

/// State of one pointer, based on its down value rather than subsequent
/// recompositions or external writes. Wrong-axis movement is never reclaimed.
internal class BernSwipeTrack(
    private val from: Double,
    private val horizontal: Boolean,
    private val distance: Double,
    private val min: Double,
    private val max: Double,
    private val slop: Float,
) {
    var accepted = false
        private set
    var rejected = false
        private set
    fun move(x: Float, y: Float): Double? {
        if (rejected) return null
        val primary = kotlin.math.abs(if (horizontal) x else y)
        val cross = kotlin.math.abs(if (horizontal) y else x)
        if (!accepted) {
            if (maxOf(primary, cross) <= slop) return null
            if (primary <= cross) { rejected = true; return null }
            accepted = true
        }
        return (from + (if (horizontal) x else -y) / distance * (max - min)).coerceIn(min, max)
    }
}

internal fun bernSwipeTrackValue(
    x: Float,
    y: Float,
    width: Int,
    height: Int,
    horizontal: Boolean,
    rtl: Boolean,
    min: Double,
    max: Double,
): Double {
    val span = (if (horizontal) width else height).toDouble()
    val fraction = if (span > 0.0) {
        if (horizontal) {
            val raw = (x.toDouble() / span).coerceIn(0.0, 1.0)
            if (rtl) 1.0 - raw else raw
        } else {
            (1.0 - y.toDouble() / span).coerceIn(0.0, 1.0)
        }
    } else {
        0.0
    }
    return (min + fraction * (max - min)).coerceIn(min, max)
}

/// Completion is one phase: callbacks read the final draft before clearing
/// active can wake a Watch that synchronizes it from external state.
internal fun bernCommitSwipe(update: () -> Unit, action: () -> Unit, onCommit: () -> Unit, clear: () -> Unit) {
    try { update(); action(); onCommit() } finally { clear() }
}

@Composable
private fun bernGestureActive(): Boolean {
    if (!LocalBernPageVisible.current) return false
    val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current.lifecycle
    val state by lifecycle.currentStateAsState()
    return state.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED) &&
        androidx.compose.ui.platform.LocalWindowInfo.current.isWindowFocused
}

/// Drag intent is decided before child clickables/scrollables receive the
/// event. Only the winning axis consumes; cancellation never commits.
@Composable
fun BernSwipe(
    label: String,
    value: Double,
    onValue: (Double) -> Unit,
    min: Double,
    max: Double,
    horizontal: Boolean,
    distance: Double,
    commit: () -> Unit,
    track: Boolean = false,
    continuous: Boolean = false,
    onActive: (Boolean) -> Unit = {},
    onCommit: () -> Unit = {},
    content: @Composable () -> Unit,
) {
    val accepting = bernGestureActive()
    val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    val current by rememberUpdatedState(value)
    val change by rememberUpdatedState(onValue)
    val action by rememberUpdatedState(commit)
    val active by rememberUpdatedState(onActive)
    val finished by rememberUpdatedState(onCommit)
    DisposableEffect(Unit) { active(false); onDispose { active(false) } }
    val gestures = Modifier.pointerInput(min, max, horizontal, distance, track, rtl, continuous, accepting) {
        if (!accepting) { active(false); return@pointerInput }
        try {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                if (track) {
                    down.consume()
                    val v0 = bernSwipeTrackValue(down.position.x, down.position.y, size.width, size.height, horizontal, rtl, min, max)
                    var last = v0
                    try {
                        active(true)
                        change(v0)
                        if (continuous) action()
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            val pointer = event.changes.firstOrNull { it.id == down.id } ?: break
                            if (pointer.isConsumed || event.changes.count { it.pressed } > 1) break
                            if (!pointer.pressed) {
                                val next = bernSwipeTrackValue(pointer.position.x, pointer.position.y, size.width, size.height, horizontal, rtl, min, max)
                                pointer.consume()
                                bernCommitSwipe(
                                    update = { if (next != last) { last = next; change(next); if (continuous) action() } },
                                    action = { if (!continuous) action() },
                                    onCommit = { finished() },
                                    clear = { active(false) },
                                )
                                break
                            }
                            pointer.consume()
                            val next = bernSwipeTrackValue(pointer.position.x, pointer.position.y, size.width, size.height, horizontal, rtl, min, max)
                            if (next != last) { last = next; change(next); if (continuous) action() }
                        }
                    } finally { active(false) }
                    return@awaitEachGesture
                }
                val trackDrag = BernSwipeTrack(current, horizontal, distance.dp.toPx().toDouble(), min, max, viewConfiguration.touchSlop)
                var last = current
                try {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        val pointer = event.changes.firstOrNull { it.id == down.id } ?: break
                        if (pointer.isConsumed || event.changes.count { it.pressed } > 1) break
                        if (!pointer.pressed) {
                            if (trackDrag.accepted) {
                                val delta = pointer.position - down.position
                                val next = trackDrag.move(delta.x, delta.y)
                                pointer.consume()
                                bernCommitSwipe(
                                    update = { if (next != null && next != last) { change(next); if (continuous) action() } },
                                    action = { if (!continuous) action() },
                                    onCommit = { finished() },
                                    clear = { active(false) },
                                )
                            }
                            break
                        }
                        val delta = pointer.position - down.position
                        val wasAccepted = trackDrag.accepted
                        val next = trackDrag.move(delta.x, delta.y)
                        if (trackDrag.rejected) break
                        if (next != null) {
                            if (!wasAccepted) active(true)
                            pointer.consume()
                            if (next != last) { last = next; change(next); if (continuous) action() }
                        } else {
                            // A descendant or ancestor may have taken the gesture on Main.
                            if (awaitPointerEvent(PointerEventPass.Final).changes.any { it.isConsumed }) break
                        }
                    }
                } finally { active(false) }
            }
        } finally { active(false) }
    }
    Box(
        Modifier
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(value.toFloat(), min.toFloat()..max.toFloat())
                setProgress { target ->
                    bernCommitSwipe(
                        update = { change(target.toDouble().coerceIn(min, max)) },
                        action = { action() },
                        onCommit = { finished() },
                        clear = { active(false) },
                    )
                    true
                }
            }
            .then(gestures),
    ) { content() }
}

/// Native clickables still own keyboard, semantics and pressed indication.
/// For pointer input only, intercept a valid up before their Main pass, and
/// use the platform's double-tap time/slop. Watch Final too: a child Swipe
/// may consume a move after this modifier saw its Initial pass.
@Composable
fun Modifier.bernDoubleTap(enabled: Boolean, onClick: () -> Unit, onDoubleTap: (() -> Unit)?): Modifier {
    if (onDoubleTap == null) return this
    val click by rememberUpdatedState(onClick)
    val double by rememberUpdatedState(onDoubleTap)
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<Job?>(null) }
    var firstUp by remember { mutableStateOf(0L) }
    var firstPosition by remember { mutableStateOf(Offset.Zero) }
    val config = LocalViewConfiguration.current
    val accepting = enabled && bernGestureActive()
    DisposableEffect(accepting) { onDispose { pending?.cancel(); pending = null } }
    return pointerInput(accepting, config) {
        if (!accepting) return@pointerInput
        try {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                val since = down.uptimeMillis - firstUp
                val second = pending != null && since in config.doubleTapMinTimeMillis..config.doubleTapTimeoutMillis &&
                    (down.position - firstPosition).getDistance() <= config.touchSlop * 2
                if (second) { pending?.cancel(); pending = null }
                var cancelled = down.isConsumed
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val pointer = event.changes.firstOrNull { it.id == down.id } ?: break
                    if (pointer.isConsumed || event.changes.count { it.pressed } > 1 ||
                        (pointer.position - down.position).getDistance() > config.touchSlop) cancelled = true
                    if (cancelled) { pending?.cancel(); pending = null }
                    if (!pointer.pressed) {
                        if (!cancelled) {
                            pointer.consume()
                            if (second) double?.invoke()
                            else {
                                firstUp = pointer.uptimeMillis
                                firstPosition = pointer.position
                                pending?.cancel()
                                pending = scope.launch {
                                    delay(config.doubleTapTimeoutMillis)
                                    pending = null
                                    click()
                                }
                            }
                        }
                        break
                    }
                    if (awaitPointerEvent(PointerEventPass.Final).changes.any { it.isConsumed }) {
                        cancelled = true
                        pending?.cancel(); pending = null
                    }
                }
            }
        } finally { pending?.cancel(); pending = null }
    }
}

/// Fires `onClick` repeatedly while held past `repeatDelayMs`, every
/// `repeatIntervalMs`. Short taps and keyboard/accessibility activation stay on
/// the underlying native button; once repeat fires, remaining pointer events up
/// through release are consumed so the native button does not fire an extra
/// click on release.
@Composable
fun Modifier.bernRepeat(
    enabled: Boolean,
    repeat: Boolean,
    repeatDelayMs: Long = 350L,
    repeatIntervalMs: Long = 100L,
    onClick: () -> Unit,
): Modifier {
    var suppressRelease by remember { mutableStateOf(false) }
    if (!enabled) {
        if (suppressRelease) suppressRelease = false
        return this
    }
    if (!repeat && !suppressRelease) return this
    val currentOnClick by rememberUpdatedState(onClick)
    val currentEnabled by rememberUpdatedState(enabled)
    val currentRepeat by rememberUpdatedState(repeat)
    val scope = rememberCoroutineScope()
    val config = LocalViewConfiguration.current
    val accepting = enabled && repeat && bernGestureActive()
    val currentAccepting by rememberUpdatedState(accepting)
    var repeatJob by remember { mutableStateOf<Job?>(null) }
    DisposableEffect(accepting) {
        if (!accepting) {
            repeatJob?.cancel()
            repeatJob = null
        }
        onDispose {
            repeatJob?.cancel()
            repeatJob = null
        }
    }
    val delayMs = repeatDelayMs.coerceAtLeast(1L)
    val intervalMs = repeatIntervalMs.coerceAtLeast(1L)
    return pointerInput(delayMs, intervalMs, config) {
        try {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                if (!currentAccepting || down.isConsumed || currentEvent.buttons.isSecondaryPressed) {
                    return@awaitEachGesture
                }
                var fired = false
                var cancelled = false
                val job = scope.launch {
                    delay(delayMs)
                    if (cancelled || !currentAccepting || !currentEnabled || !currentRepeat) return@launch
                    fired = true
                    suppressRelease = true
                    currentOnClick()
                    while (!cancelled && currentAccepting && currentEnabled && currentRepeat) {
                        delay(intervalMs)
                        if (cancelled || !currentAccepting || !currentEnabled || !currentRepeat) break
                        currentOnClick()
                    }
                }
                repeatJob = job
                try {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        val pointer = event.changes.firstOrNull { it.id == down.id } ?: break
                        val multiTouch = event.changes.count { it.pressed } > 1
                        val outOfBounds = pointer.position.x < 0f || pointer.position.y < 0f ||
                            pointer.position.x > size.width.toFloat() || pointer.position.y > size.height.toFloat()
                        val movedTooFar = (pointer.position - down.position).getDistance() > config.touchSlop
                        if (pointer.isConsumed || multiTouch || outOfBounds || movedTooFar ||
                            !currentAccepting || !currentEnabled || !currentRepeat) {
                            cancelled = true
                            job.cancel()
                        }
                        if (fired) {
                            pointer.consume()
                        }
                        if (!pointer.pressed) {
                            job.cancel()
                            break
                        }
                        val finalEvent = awaitPointerEvent(PointerEventPass.Final)
                        val finalPointer = finalEvent.changes.firstOrNull { it.id == down.id }
                        if (finalPointer == null) {
                            cancelled = true
                            job.cancel()
                            break
                        }
                        if (!fired && finalEvent.changes.any { it.isConsumed }) {
                            cancelled = true
                            job.cancel()
                        }
                        if (cancelled && !fired) break
                    }
                } finally {
                    job.cancel()
                    if (repeatJob === job) repeatJob = null
                    suppressRelease = false
                }
            }
        } finally {
            repeatJob?.cancel()
            repeatJob = null
            suppressRelease = false
        }
    }
}

// MARK: - Pointer events of elements

/// The pointer events of an element other than a button, around it without
/// layout of its own: the element is measured with the constraints the box
/// is given and the box takes its size, so `modifier` carries only the
/// element's share of the row or column it stands in. What is composed
/// after the element, such as the popup of its menu, takes no room.
@Composable
fun BernPointerBox(
    modifier: Modifier,
    onDoubleTap: (() -> Unit)?,
    onMenu: (() -> Unit)?,
    onWheelUp: (() -> Unit)?,
    onWheelDown: (() -> Unit)?,
    onHover: (() -> Unit)? = null,
    hoverDelay: Double = 0.0,
    onHoveredChange: ((Boolean) -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val events = modifier
        .then(if (onMenu != null) Modifier.bernMenuPress(onMenu) else Modifier)
        .bernDoubleTapThrough(onDoubleTap)
        .bernWheel(onWheelUp, onWheelDown)
        .bernHover(onHover, hoverDelay, onHoveredChange)
    Layout(content, events) { measurables, constraints ->
        val placeables = measurables.map { it.measure(constraints) }
        val width = constraints.constrainWidth(placeables.maxOfOrNull { it.width } ?: 0)
        val height = constraints.constrainHeight(placeables.maxOfOrNull { it.height } ?: 0)
        layout(width, height) { placeables.forEach { it.place(0, 0) } }
    }
}

/// Tracks mouse pointer hover over the element: reports enter/leave through
/// `onHoveredChange` and/or runs `onHover` after `hoverDelay` seconds
/// (immediately when 0). Leaving cancels any pending trigger; touch and pens
/// do not hover it.
@Composable
fun Modifier.bernHover(
    onHover: (() -> Unit)?,
    hoverDelay: Double = 0.0,
    onHoveredChange: ((Boolean) -> Unit)? = null,
): Modifier {
    if (onHover == null && onHoveredChange == null) return this
    val action by rememberUpdatedState(onHover)
    val stateChange by rememberUpdatedState(onHoveredChange)
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<Job?>(null) }
    var inside by remember { mutableStateOf(false) }
    DisposableEffect(hoverDelay) {
        onDispose {
            pending?.cancel()
            pending = null
            if (inside) {
                inside = false
                stateChange?.invoke(false)
            }
        }
    }
    return pointerInput(hoverDelay) {
        try {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val mouse = event.changes.any { it.type == PointerType.Mouse }
                    when (event.type) {
                        PointerEventType.Enter -> if (mouse && !inside) {
                            inside = true
                            stateChange?.invoke(true)
                            pending?.cancel()
                            pending = null
                            if (action != null) {
                                val delayMs = (hoverDelay * 1000.0).toLong().coerceAtLeast(0L)
                                pending = scope.launch {
                                    delay(delayMs)
                                    pending = null
                                    action?.invoke()
                                }
                            }
                        }
                        PointerEventType.Exit -> {
                            if (inside) {
                                inside = false
                                stateChange?.invoke(false)
                            }
                            pending?.cancel()
                            pending = null
                        }
                    }
                }
            }
        } finally {
            if (inside) {
                inside = false
                stateChange?.invoke(false)
            }
            pending?.cancel()
            pending = null
        }
    }
}

/// Runs `onDoubleTap` for a second tap or click soon after a first one near
/// it. Unlike a button's, the taps still reach what is inside, a slider's
/// drag or a video's controls: only the release of the second is taken, so
/// the content does not take it as a tap of its own.
@Composable
fun Modifier.bernDoubleTapThrough(onDoubleTap: (() -> Unit)?): Modifier {
    if (onDoubleTap == null) return this
    val double by rememberUpdatedState(onDoubleTap)
    val accepting = bernGestureActive()
    return pointerInput(accepting) {
        if (!accepting) return@pointerInput
        var firstUp = 0L
        var firstPosition = Offset.Zero
        var armed = false
        awaitEachGesture {
            // Observe on the Main pass (bottom-up) so child buttons, sliders and
            // nested DoubleTap owners consume their own taps first.
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Main)
            val config = viewConfiguration
            val second = armed &&
                down.uptimeMillis - firstUp in config.doubleTapMinTimeMillis..config.doubleTapTimeoutMillis &&
                (down.position - firstPosition).getDistance() <= config.touchSlop * 2
            armed = false
            if (currentEvent.buttons.isSecondaryPressed) return@awaitEachGesture
            var tap = !down.isConsumed
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Main)
                val pointer = event.changes.firstOrNull { it.id == down.id } ?: break
                if (pointer.isConsumed || event.changes.count { it.pressed } > 1 ||
                    (pointer.position - down.position).getDistance() > config.touchSlop) tap = false
                if (!pointer.pressed) {
                    // A press held as long as a long press is not a tap.
                    if (tap && pointer.uptimeMillis - down.uptimeMillis < config.longPressTimeoutMillis) {
                        if (second) {
                            pointer.consume()
                            double()
                        } else {
                            armed = true
                            firstUp = pointer.uptimeMillis
                            firstPosition = pointer.position
                        }
                    }
                    break
                }
            }
        }
    }
}

/// Runs `onUp` or `onDown` once for each notch a mouse wheel or trackpad
/// scrolls over the element, adding up partial turns. The element takes the
/// scrolling in a direction it answers, so scroll views around it do not
/// move; in the other direction they do. Compose reports a notch as a
/// vertical scroll delta of 1, negative toward the top.
@Composable
fun Modifier.bernWheel(onUp: (() -> Unit)?, onDown: (() -> Unit)?): Modifier {
    if (onUp == null && onDown == null) return this
    val up by rememberUpdatedState(onUp)
    val down by rememberUpdatedState(onDown)
    return pointerInput(Unit) {
        var turned = 0f
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent()
                if (event.type != PointerEventType.Scroll) continue
                for (change in event.changes) {
                    val delta = change.scrollDelta.y
                    if (delta == 0f || change.isConsumed) continue
                    val action = (if (delta < 0f) up else down) ?: continue
                    change.consume()
                    // Turning back starts over.
                    if (turned != 0f && (turned < 0f) != (delta < 0f)) turned = 0f
                    turned += delta
                    while (turned <= -1f) { turned += 1f; action() }
                    while (turned >= 1f) { turned -= 1f; action() }
                }
            }
        }
    }
}

/// The width of a Material 3 slider's thumb at rest; the track starts and
/// ends half of it inside the slider's edges.
private val BernSliderThumbWidth = 4.dp

/// Reports where a mouse or stylus hovering a Material 3 slider is along its
/// track, from 0 at its start to 1 at its end, and null once it leaves or the
/// slider goes; touch reports nothing. A report that would not change the
/// last one is not made.
@Composable
fun Modifier.bernSliderHover(onHover: ((Double?) -> Unit)?): Modifier {
    if (onHover == null) return this
    val report by rememberUpdatedState(onHover)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    return pointerInput(rtl) {
        var last: Double? = null
        fun put(next: Double?) {
            if (next == last) return
            last = next
            report(next)
        }
        try {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val change = event.changes.firstOrNull() ?: continue
                    if (change.type == PointerType.Touch) continue
                    when (event.type) {
                        PointerEventType.Exit -> put(null)
                        PointerEventType.Enter, PointerEventType.Move -> {
                            val inset = BernSliderThumbWidth.toPx() / 2f
                            val track = size.width - inset * 2f
                            val along = if (track <= 0f) 0.0
                                else ((change.position.x - inset) / track).toDouble().coerceIn(0.0, 1.0)
                            put(if (rtl) 1.0 - along else along)
                        }
                        else -> {}
                    }
                }
            }
        } finally {
            put(null)
        }
    }
}

/// One override stack per Android Window, not per composable. A newly
/// resumed owner inherits the current override without writing it. Only
/// the top owner writes; removing an older owner leaves that override alone.
internal class BernBrightnessOverrides(
    private val readOverride: () -> Float,
    private val readEffective: () -> Double?,
    private val write: (Float) -> Unit,
) {
    private val owners = linkedMapOf<Any, Float>()
    private var original: Float? = null
    fun acquire(owner: Any): Double? {
        val saved = readOverride()
        val effective = if (saved.isFinite() && saved in 0f..1f) saved.toDouble() else readEffective()
        if (!saved.isFinite() || effective == null || !effective.isFinite()) return null
        if (owners.isEmpty()) original = saved
        owners[owner] = saved
        return effective.coerceIn(0.0, 1.0)
    }
    fun update(owner: Any, value: Float) {
        if (owner !in owners || !value.isFinite()) return
        owners[owner] = value
        if (owners.keys.last() === owner) write(value)
    }
    fun release(owner: Any) {
        if (owner !in owners) return
        val wasTop = owners.keys.last() === owner
        owners.remove(owner)
        if (!wasTop) return
        val restore = owners.values.lastOrNull() ?: original
        if (owners.isEmpty()) original = null
        if (restore != null) write(restore)
    }
}

/// A component's membership of its window's shared override stack. -1 is
/// inherited brightness, so the stack restores it verbatim, not an estimate.
internal class BernBrightnessLease(
    private val overrides: BernBrightnessOverrides,
    private val publish: (Double) -> Unit,
    private val available: (Boolean) -> Unit,
) {
    private var active = false
    private var last = Double.NaN
    fun resume() {
        if (active) return
        val effective = overrides.acquire(this)
        if (effective == null) { available(false); return }
        active = true
        last = effective
        publish(last)
        available(true)
    }
    fun update(value: Double) {
        if (!active || !value.isFinite()) return
        val next = value.coerceIn(0.0, 1.0)
        if (next == last) return
        last = next
        overrides.update(this, next.toFloat())
    }
    fun pause() {
        if (active) {
            active = false
            overrides.release(this)
        }
        available(false)
    }
}

internal object BernWindowBrightness {
    private val windows = java.util.WeakHashMap<android.view.Window, BernBrightnessOverrides>()
    fun overrides(window: android.view.Window): BernBrightnessOverrides = windows.getOrPut(window) {
        // The value must not strongly retain its weak map key through its
        // read/write callbacks after every composable has left the window.
        val reference = java.lang.ref.WeakReference(window)
        BernBrightnessOverrides(
            readOverride = { reference.get()?.attributes?.screenBrightness ?: Float.NaN },
            readEffective = {
                reference.get()?.let { target ->
                    try {
                        val setting = android.provider.Settings.System.getInt(target.context.contentResolver, android.provider.Settings.System.SCREEN_BRIGHTNESS, -1)
                        if (setting >= 0) setting / 255.0 else null
                    } catch (_: SecurityException) { null }
                }
            },
            write = { value -> reference.get()?.let { target ->
                target.attributes = target.attributes.apply { screenBrightness = value }
            } },
        )
    }
}

/// Window-local brightness: mount/resume read first, never overwrite on
/// mount; only subsequent draft changes write. Pause/blur/unmount restore
/// the exact previous override without changing the global system setting.
@Composable
fun BernScreenBrightness(value: Double, onValue: (Double) -> Unit, onAvailable: (Boolean) -> Unit) {
    val context = LocalContext.current
    val view = androidx.compose.ui.platform.LocalView.current
    val activity = context as? android.app.Activity
    val window = (view.parent as? androidx.compose.ui.window.DialogWindowProvider)?.window ?: activity?.window
    val owner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    val focused = androidx.compose.ui.platform.LocalWindowInfo.current.isWindowFocused
    val host = LocalBernWindow.current
    val pageVisible = LocalBernPageVisible.current
    val onTop = pageVisible && (BernHost.sheets.lastOrNull() ?: BernHost.primary) == host.slot
    val current by rememberUpdatedState(value)
    val publish by rememberUpdatedState(onValue)
    val available by rememberUpdatedState(onAvailable)
    val lease = remember(window) {
        window?.let { target ->
            BernBrightnessLease(BernWindowBrightness.overrides(target), { publish(it) }, { available(it) })
        }
    }
    DisposableEffect(lease) { onDispose { lease?.pause() } }
    LaunchedEffect(owner, lease, focused, onTop) {
        if (lease == null || !focused || !onTop) { lease?.pause(); available(false); return@LaunchedEffect }
        owner.lifecycle.repeatOnLifecycle(androidx.lifecycle.Lifecycle.State.RESUMED) {
            try {
                lease.resume()
                // The initial collection belongs to the previous composition;
                // resume publishes the effective value, whose echo is equal.
                snapshotFlow { current }.drop(1).collect { lease.update(it) }
            } finally { lease.pause() }
        }
    }
}

// MARK: - Rails

/// Where a child of a `Rail` sits: at the fraction `at` of its length, or
/// between the fractions `from` and `to`. Backed by `State<Float>` so
/// `BernRail` reads animated fractions during layout rather than recomposing
/// `BernPlace` every animation frame.
@Stable
class BernRailSpot(
    private val atState: State<Float>?,
    private val fromState: State<Float>,
    private val toState: State<Float>,
) {
    constructor(at: Float?, from: Float, to: Float) : this(
        at?.let { mutableFloatStateOf(it) },
        mutableFloatStateOf(from),
        mutableFloatStateOf(to),
    )

    val at: Float? get() = atState?.value
    val from: Float get() = fromState.value
    val to: Float get() = toState.value
}

/// Which point of a child placed `at` a fraction stands on it.
enum class BernRailAnchor { Start, Center, End }

/// A strip along one axis that places each child at a fraction of its
/// length, or between two. It takes the length it is given; across, it is
/// as thick as the thickest child, or as its parent makes it, and a child
/// between two fractions without a size of its own across fills that
/// thickness. Children are centered across, may stand past the ends and
/// are not clipped; the rail itself takes no touches. With `overhang` the
/// scale runs that far past both ends.
@Composable
fun BernRail(vertical: Boolean, anchor: BernRailAnchor, modifier: Modifier = Modifier, overhang: Dp = 0.dp, content: @Composable () -> Unit) {
    Layout(content, modifier) { measurables, constraints ->
        val past = overhang.roundToPx()
        // Sizes along the axis and across it, whichever the axis is.
        fun along(width: Int, height: Int) = if (vertical) height else width
        fun across(width: Int, height: Int) = if (vertical) width else height
        val maxAcross = if (vertical) constraints.maxWidth else constraints.maxHeight
        val minAcross = if (vertical) constraints.minWidth else constraints.minHeight
        val spots = measurables.map { it.layoutId as? BernRailSpot ?: BernRailSpot(0f, 0f, 0f) }
        // A child at a point keeps its own size.
        val loose = if (vertical) Constraints(maxWidth = maxAcross) else Constraints(maxHeight = maxAcross)
        val points = measurables.mapIndexed { index, measurable ->
            if (spots[index].at != null) measurable.measure(loose) else null
        }
        val length = when {
            vertical && constraints.hasBoundedHeight -> constraints.maxHeight
            !vertical && constraints.hasBoundedWidth -> constraints.maxWidth
            else -> points.maxOfOrNull { it?.let { placed -> along(placed.width, placed.height) } ?: 0 } ?: 0
        }
        fun fraction(value: Float) = value.coerceIn(0f, 1f)
        val scale = length + 2 * past
        val spans = spots.map { spot -> (abs(fraction(spot.to) - fraction(spot.from)) * scale).roundToInt() }
        var thickness = minAcross
        points.forEach { placed -> if (placed != null) thickness = maxOf(thickness, across(placed.width, placed.height)) }
        measurables.forEachIndexed { index, measurable ->
            if (points[index] == null) {
                val own = if (vertical) measurable.maxIntrinsicWidth(spans[index]) else measurable.maxIntrinsicHeight(spans[index])
                thickness = maxOf(thickness, own)
            }
        }
        thickness = minOf(thickness, maxAcross)
        val placeables = measurables.mapIndexed { index, measurable ->
            points[index] ?: measurable.measure(
                if (vertical) {
                    Constraints(minWidth = 0, maxWidth = thickness, minHeight = spans[index], maxHeight = spans[index])
                } else {
                    Constraints(minWidth = spans[index], maxWidth = spans[index], minHeight = 0, maxHeight = thickness)
                },
            )
        }
        val width = constraints.constrainWidth(if (vertical) thickness else length)
        val height = constraints.constrainHeight(if (vertical) length else thickness)
        layout(width, height) {
            placeables.forEachIndexed { index, placeable ->
                val spot = spots[index]
                val size = along(placeable.width, placeable.height)
                val at = spot.at
                val start = if (at != null) {
                    val shift = when (anchor) {
                        BernRailAnchor.Start -> 0
                        BernRailAnchor.Center -> size / 2
                        BernRailAnchor.End -> size
                    }
                    (fraction(at) * scale).roundToInt() - past - shift
                } else {
                    (minOf(fraction(spot.from), fraction(spot.to)) * scale).roundToInt() - past
                }
                val cross = (thickness - across(placeable.width, placeable.height)) / 2
                if (vertical) placeable.placeRelative(cross, start) else placeable.placeRelative(start, cross)
            }
        }
    }
}

/// An element on the rail it stands in, at `at` or between `from` and
/// `to`; with `motion` it springs to a new place without recomposing its
/// content each animation frame.
@Composable
fun BernPlace(at: Double?, from: Double?, to: Double?, motion: BernMotion?, content: @Composable () -> Unit) {
    val atState = if (at != null) bernFractionState(at, motion) else null
    val fromState = bernFractionState(from ?: 0.0, motion)
    val toState = bernFractionState(to ?: 0.0, motion)
    val spot = remember(atState, fromState, toState) { BernRailSpot(atState, fromState, toState) }
    Box(Modifier.layoutId(spot), propagateMinConstraints = true) { content() }
}

/// A fraction state that follows `value`, with `motion`'s spring when given.
@Composable
private fun bernFractionState(value: Double, motion: BernMotion?): State<Float> {
    val target = value.toFloat()
    if (motion == null || bernReduceMotion()) return rememberUpdatedState(target)
    return animateFloatAsState(target, motion.spec(), label = "fraction")
}

// @bern:wear-skip-start
// MARK: - Popover buttons

/// A button that shows `content` in a popover, such as a volume slider;
/// the content is composed only while the popover shows. With `presented`
/// the popover follows a session field and writes it back; external
/// entries open it with `activate`. With an icon only the icon shows; in a
/// top bar (`plain`) a label shows as a text button.
@Composable
fun BernPopoverButton(
    target: String,
    label: String,
    icon: ImageVector?,
    presented: Boolean?,
    onPresented: ((Boolean) -> Unit)?,
    shortcut: String?,
    plain: Boolean,
    windowTheme: Boolean = false,
    style: BernStyle? = null,
    iconSize: Float? = null,
    shape: BernShape? = null,
    placement: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    var own by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) own = false }
    val showing = (presented ?: own) && pageVisible
    val show: (Boolean) -> Unit = { value -> if (onPresented != null) onPresented(value) else own = value }
    val iconModifier = if (iconSize != null) Modifier.size(bernIconSize(iconSize)) else Modifier
    val density = LocalDensity.current
    BernControl(
        target, "popover_button", label,
        actions = BernControlActions(activate = { show(true) }, value = { if (showing) "open" else "closed" }),
    )
    if (shortcut != null) BernShortcut(shortcut) { show(true) }
    val height = shape?.height
    val form = if (shape?.capsule == true) CircleShape else ButtonDefaults.shape
    val padding = if (height != null) PaddingValues(horizontal = 16.dp, vertical = 0.dp) else ButtonDefaults.ContentPadding
    val buttonModifier = if (height != null) Modifier.height(height) else Modifier
    Box(Modifier.testTag(target)) {
        when {
            icon != null && (height != null || shape?.capsule == true) && !plain -> FilledTonalIconButton(
                onClick = { show(!showing) },
                modifier = if (height != null) Modifier.size(height) else Modifier,
            ) { Icon(icon, contentDescription = label, modifier = iconModifier) }
            icon != null -> IconButton(
                onClick = { show(!showing) },
                modifier = if (height != null) Modifier.size(height) else Modifier,
            ) { Icon(icon, contentDescription = label, modifier = iconModifier) }
            plain -> TextButton(onClick = { show(!showing) }, modifier = buttonModifier, shape = form, contentPadding = padding) { Text(label) }
            else -> FilledTonalButton(onClick = { show(!showing) }, modifier = buttonModifier, shape = form, contentPadding = padding) { Text(label) }
        }
        val panelDark = if (windowTheme) when (BernThemeState.appearance?.lowercase()) {
            "dark" -> true
            "light" -> false
            else -> isSystemInDarkTheme()
        } else bernDark()
        BernAppearance(panelDark) {
            val palette = bernPalette()
            val containerColor = style?.base?.background?.let(palette::color) ?: MaterialTheme.colorScheme.surfaceContainer
            val elevation = if (style?.base?.background != null) 0.dp else 3.dp
            val body: @Composable () -> Unit = {
                BernPopupContent {
                    CompositionLocalProvider(LocalContentColor provides (style?.base?.foreground?.let(palette::color) ?: MaterialTheme.colorScheme.onSurface)) {
                        Column(
                            Modifier.padding(16.dp).widthIn(min = 240.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            content = content,
                        )
                    }
                }
            }
            if (placement != null) {
                if (showing) {
                    val gapPx = with(density) { 4.dp.roundToPx() }
                    Popup(
                        popupPositionProvider = BernPopupPositionProvider(placement, gapPx),
                        onDismissRequest = { show(false) },
                        properties = PopupProperties(focusable = true),
                    ) {
                        Surface(
                            shape = MenuDefaults.shape,
                            color = containerColor,
                            tonalElevation = elevation,
                            shadowElevation = MenuDefaults.ShadowElevation,
                            content = body,
                        )
                    }
                }
            } else {
                DropdownMenu(
                    expanded = showing, onDismissRequest = { show(false) },
                    containerColor = containerColor,
                    tonalElevation = elevation,
                ) { body() }
            }
        }
    }
}

// @bern:wear-skip-end

// MARK: - Where a scroll view opens

/// A scroll state that opens with the point at `at` of the content at the
/// same fraction of the view: once the first layout knows how far it can
/// scroll, it stands at `at` of that.
@Composable
fun rememberBernScroll(at: Float): ScrollState {
    val state = rememberScrollState()
    LaunchedEffect(Unit) {
        val most = snapshotFlow { state.maxValue }.first { it in 1 until Int.MAX_VALUE }
        state.scrollTo((at.coerceIn(0f, 1f) * most).roundToInt())
    }
    return state
}

/// A scroll state that opens with the point at `at` of the content in the
/// middle of the view, or as near the middle as the content reaches. A
/// bound `at` is read once, as the view opens.
@Composable
fun rememberBernCenterScroll(at: Float): ScrollState {
    val state = rememberScrollState()
    val fraction = remember { at.coerceIn(0f, 1f) }
    LaunchedEffect(Unit) {
        val most = snapshotFlow { state.maxValue }.first { it in 1 until Int.MAX_VALUE }
        val port = snapshotFlow { state.viewportSize }.first { it > 0 }
        val middle = fraction * (most + port) - port / 2f
        state.scrollTo(middle.roundToInt().coerceIn(0, most))
    }
    return state
}

private class BernScrollRestoreHolder {
    var activeKey: String = ""
    var initialized: Boolean = false
    var pendingTarget: Int? = null
    var lastApplied: Int? = null
    var applying: Boolean = false
    var userInteracted: Boolean = false
}

/// Persists and restores `state`'s scroll offset along the scroll axis for
/// non-empty `restoreKey` values within the enclosing window.
@Composable
internal fun BernScrollRestoreEffect(
    state: ScrollState,
    restoreKey: String,
    hasExternalScroll: () -> Boolean = { false },
) {
    val window = LocalBernWindow.current
    val holder = remember(state) { BernScrollRestoreHolder() }
    val external by rememberUpdatedState(hasExternalScroll)

    LaunchedEffect(state, restoreKey) {
        if (!holder.initialized || holder.activeKey != restoreKey) {
            if (holder.initialized && holder.activeKey.isNotEmpty() && holder.pendingTarget == null) {
                window.scrollOffsets[holder.activeKey] = state.value.coerceAtLeast(0)
            }
            val hadKey = holder.initialized && holder.activeKey.isNotEmpty()
            holder.initialized = true
            holder.activeKey = restoreKey
            holder.userInteracted = false
            holder.lastApplied = null
            val saved = if (restoreKey.isNotEmpty()) window.scrollOffsets[restoreKey] else null
            holder.pendingTarget = when {
                saved != null -> saved.coerceAtLeast(0)
                hadKey && restoreKey.isNotEmpty() -> 0
                else -> null
            }
        }
        if (holder.pendingTarget == null) return@LaunchedEffect
        snapshotFlow { state.maxValue }.collect { max ->
            val target = holder.pendingTarget ?: return@collect
            if (holder.userInteracted || max == Int.MAX_VALUE) return@collect
            if (target <= 0) {
                holder.applying = true
                try {
                    state.scrollTo(0)
                } finally {
                    holder.applying = false
                }
                holder.pendingTarget = null
                holder.lastApplied = null
                return@collect
            }
            if (max <= 0) return@collect
            val clamped = target.coerceAtMost(max)
            holder.lastApplied = clamped
            holder.applying = true
            try {
                state.scrollTo(clamped)
            } finally {
                holder.applying = false
            }
            if (max >= target) {
                holder.pendingTarget = null
                holder.lastApplied = null
            }
        }
    }

    LaunchedEffect(state) {
        snapshotFlow { Triple(state.value, state.isScrollInProgress, external()) }
            .collect { (value, inProgress, ext) ->
                if (holder.applying) return@collect
                val currentKey = holder.activeKey
                if (currentKey.isEmpty()) return@collect
                if (holder.pendingTarget != null) {
                    val last = holder.lastApplied
                    val userMoved = (inProgress && !ext) ||
                        (last != null && kotlin.math.abs(value - last) > 2 && (value > 1 || last > 2))
                    if (userMoved) {
                        holder.userInteracted = true
                        holder.pendingTarget = null
                        holder.lastApplied = null
                        window.scrollOffsets[currentKey] = value.coerceAtLeast(0)
                    }
                } else {
                    window.scrollOffsets[currentKey] = value.coerceAtLeast(0)
                }
            }
    }

    androidx.compose.runtime.DisposableEffect(state) {
        onDispose {
            if (holder.activeKey.isNotEmpty() && holder.pendingTarget == null) {
                window.scrollOffsets[holder.activeKey] = state.value.coerceAtLeast(0)
            }
        }
    }
}

/// A scroll state that persists and restores its offset under `restoreKey`
/// within the enclosing window, falling back to `openAt` or `openCenter` when
/// no saved offset exists yet.
@Composable
fun rememberBernRestoredScroll(
    restoreKey: String,
    openAt: Float? = null,
    openCenter: Float? = null,
): ScrollState {
    val window = LocalBernWindow.current
    val initial = remember { if (restoreKey.isNotEmpty()) window.scrollOffsets[restoreKey] ?: 0 else 0 }
    val hasInitialSaved = remember { restoreKey.isNotEmpty() && window.scrollOffsets.containsKey(restoreKey) }
    val state = rememberScrollState(initial = initial)
    BernScrollRestoreEffect(state = state, restoreKey = restoreKey)
    if (!hasInitialSaved) {
        if (openAt != null) {
            LaunchedEffect(Unit) {
                val most = snapshotFlow { state.maxValue }.first { it in 1 until Int.MAX_VALUE }
                state.scrollTo((openAt.coerceIn(0f, 1f) * most).roundToInt())
            }
        } else if (openCenter != null) {
            val fraction = remember { openCenter.coerceIn(0f, 1f) }
            LaunchedEffect(Unit) {
                val most = snapshotFlow { state.maxValue }.first { it in 1 until Int.MAX_VALUE }
                val port = snapshotFlow { state.viewportSize }.first { it > 0 }
                val middle = fraction * (most + port) - port / 2f
                state.scrollTo(middle.roundToInt().coerceIn(0, most))
            }
        }
    }
    return state
}
