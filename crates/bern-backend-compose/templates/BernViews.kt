// Bern Compose views. Generated build input; do not edit.
//
// The Material 3 realization of Bern's standard components. Each keeps the
// platform look; the generated code passes values and actions, and
// registers the control for external entries separately.

@file:androidx.compose.ui.UiComposable

package dev.bern.runtime

import androidx.compose.ui.draw.drawWithContent
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.text.drawText
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.text
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Build
import androidx.compose.material.icons.filled.Call
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Create
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Done
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Email
import androidx.compose.material.icons.filled.Face
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.LocationOn
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Phone
import androidx.compose.material.icons.filled.Place
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.ShoppingCart
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.sp
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.unit.Constraints
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.zIndex
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import kotlinx.coroutines.delay

// @bern:wear-icons-start
// MARK: - Icons

/// Bern icon names (SF Symbols naming) as Material icons. The branches are
/// generated from the backend's table (`icons.rs`), whose names the check
/// requires; only an absent icon (`""`) shows the neutral dot.
object BernIcons {
    fun get(name: String): ImageVector = when (name) {
        /*bern:icon-branches*/
        /*bern:app-icon-branches*/
        else -> dot
    }

    // Icons the core set lacks, from the Material icon paths (baseline).
    private val pause by lazy { icon("Pause", "M6,19h4L10,5L6,5v14zM14,5v14h4L18,5h-4z") }
    private val volumeUp by lazy {
        icon(
            "VolumeUp",
            "M3,9v6h4l5,5L12,4L7,9L3,9zM16.5,12c0,-1.77 -1.02,-3.29 -2.5,-4.03v8.05c1.48,-0.73 2.5,-2.25 2.5,-4.02zM14,3.23v2.06c2.89,0.86 5,3.54 5,6.71s-2.11,5.85 -5,6.71v2.06c4.01,-0.91 7,-4.49 7,-8.77s-2.99,-7.86 -7,-8.77z",
        )
    }
    private val volumeOff by lazy {
        icon(
            "VolumeOff",
            "M16.5,12c0,-1.77 -1.02,-3.29 -2.5,-4.03v2.21l2.45,2.45c0.03,-0.2 0.05,-0.41 0.05,-0.63zM19,12c0,0.94 -0.2,1.82 -0.54,2.64l1.51,1.51C20.63,14.91 21,13.5 21,12c0,-4.28 -2.99,-7.86 -7,-8.77v2.06c2.89,0.86 5,3.54 5,6.71zM4.27,3L3,4.27 7.73,9L3,9v6h4l5,5v-6.73l4.25,4.25c-0.67,0.52 -1.42,0.93 -2.25,1.18v2.06c1.38,-0.31 2.63,-0.95 3.69,-1.81L19.73,21 21,19.73l-9,-9L4.27,3zM12,4L9.91,6.09 12,8.18L12,4z",
        )
    }

    private val volumeDown by lazy {
        icon("VolumeDown", "M18.5,12c0,-1.77 -1.02,-3.29 -2.5,-4.03v8.05c1.48,-0.73 2.5,-2.25 2.5,-4.02zM5,9v6h4l5,5V4L9,9H5z")
    }
    private val volumeMute by lazy { icon("VolumeMute", "M7,9v6h4l5,5V4l-5,5H7z") }
    private val brightnessLow by lazy {
        icon("BrightnessLow", "M20,15.31L23.31,12 20,8.69V4h-4.69L12,0.69 8.69,4H4v4.69L0.69,12 4,15.31V20h4.69L12,23.31 15.31,20H20v-4.69zM12,18c-3.31,0 -6,-2.69 -6,-6s2.69,-6 6,-6 6,2.69 6,6 -2.69,6 -6,6z")
    }
    private val brightnessHigh by lazy {
        icon("BrightnessHigh", "M20,8.69V4h-4.69L12,0.69 8.69,4H4v4.69L0.69,12 4,15.31V20h4.69L12,23.31 15.31,20H20v-4.69L23.31,12 20,8.69zM12,18c-3.31,0 -6,-2.69 -6,-6s2.69,-6 6,-6 6,2.69 6,6 -2.69,6 -6,6zM12,8c-2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4 -1.79,-4 -4,-4z")
    }
    private val grid by lazy {
        icon("Grid", "M3,3v8h8V3H3zM9,9H5V5h4V9zM3,13v8h8v-8H3zM9,19H5v-4h4V19zM13,3v8h8V3H13zM19,9h-4V5h4V9zM13,13v8h8v-8H13zM19,19h-4v-4h4V19z")
    }
    private val archive by lazy {
        icon("Archive", "M20.54,5.23l-1.39,-1.68C18.88,3.21 18.47,3 18,3H6c-0.47,0 -0.88,0.21 -1.16,0.55L3.46,5.23C3.17,5.57 3,6.02 3,6.5V19c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2V6.5c0,-0.48 -0.17,-0.93 -0.46,-1.27zM12,17.5L6.5,12H10v-2h4v2h3.5L12,17.5zM5.12,5l0.81,-1h12l0.94,1H5.12z")
    }
    private val inbox by lazy {
        icon("Inbox", "M19,3H4.99c-1.11,0 -1.98,0.89 -1.98,2L3,19c0,1.1 0.88,2 1.99,2H19c1.1,0 2,-0.9 2,-2V5c0,-1.11 -0.9,-2 -2,-2zM19,15h-4c0,1.66 -1.35,3 -3,3s-3,-1.34 -3,-3H4.99V5H19v10z")
    }
    private val photo by lazy {
        icon("Photo", "M21,19V5c0,-1.1 -0.9,-2 -2,-2H5c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2zM8.5,13.5l2.5,3.01L14.5,12l4.5,6H5l3.5,-4.5z")
    }
    private val movie by lazy {
        icon("Movie", "M18,4l2,4h-3l-2,-4h-2l2,4h-3l-2,-4H8l2,4H7L5,4H4c-1.1,0 -1.99,0.9 -1.99,2L2,18c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V4h-4z")
    }
    private val music by lazy {
        icon("Music", "M12,3v10.55c-0.59,-0.34 -1.27,-0.55 -2,-0.55 -2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4V7h4V3h-6z")
    }
    private val folder by lazy {
        icon("Folder", "M10,4H4c-1.1,0 -1.99,0.9 -1.99,2L2,18c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V8c0,-1.1 -0.9,-2 -2,-2h-8l-2,-2z")
    }
    private val tag by lazy {
        icon("Tag", "M21.41,11.58l-9,-9C12.05,2.22 11.55,2 11,2H4c-1.1,0 -2,0.9 -2,2v7c0,0.55 0.22,1.05 0.59,1.42l9,9c0.36,0.36 0.86,0.58 1.41,0.58 0.55,0 1.05,-0.22 1.41,-0.59l7,-7c0.37,-0.36 0.59,-0.86 0.59,-1.41 0,-0.55 -0.23,-1.06 -0.59,-1.42zM5.5,7C4.67,7 4,6.33 4,5.5S4.67,4 5.5,4 7,4.67 7,5.5 6.33,7 5.5,7z")
    }
    private val language by lazy {
        icon("Language", "M11.99,2C6.47,2 2,6.48 2,12s4.47,10 9.99,10C17.52,22 22,17.52 22,12S17.52,2 11.99,2zM18.92,8h-2.95c-0.32,-1.25 -0.78,-2.45 -1.38,-3.56 1.84,0.63 3.37,1.91 4.33,3.56zM12,4.04c0.83,1.2 1.48,2.53 1.91,3.96h-3.82c0.43,-1.43 1.08,-2.76 1.91,-3.96zM4.26,14C4.1,13.36 4,12.69 4,12s0.1,-1.36 0.26,-2h3.38c-0.08,0.66 -0.14,1.32 -0.14,2 0,0.68 0.06,1.34 0.14,2H4.26zM5.08,16h2.95c0.32,1.25 0.78,2.45 1.38,3.56 -1.84,-0.63 -3.37,-1.9 -4.33,-3.56zM8.03,8H5.08c0.96,-1.66 2.49,-2.93 4.33,-3.56C8.81,5.55 8.35,6.75 8.03,8zM12,19.96c-0.83,-1.2 -1.48,-2.53 -1.91,-3.96h3.82c-0.43,1.43 -1.08,2.76 -1.91,3.96zM14.34,14H9.66c-0.09,-0.66 -0.16,-1.32 -0.16,-2 0,-0.68 0.07,-1.35 0.16,-2h4.68c0.09,0.65 0.16,1.32 0.16,2 0,0.68 -0.07,1.34 -0.16,2zM14.59,19.56c0.6,-1.11 1.06,-2.31 1.38,-3.56h2.95c-0.96,1.65 -2.49,2.93 -4.33,3.56zM16.36,14c0.08,-0.66 0.14,-1.32 0.14,-2 0,-0.68 -0.06,-1.34 -0.14,-2h3.38c0.16,0.64 0.26,1.31 0.26,2s-0.1,1.36 -0.26,2h-3.38z")
    }
    private val palette by lazy {
        icon("Palette", "M12,3c-4.97,0 -9,4.03 -9,9s4.03,9 9,9c0.83,0 1.5,-0.67 1.5,-1.5 0,-0.39 -0.15,-0.74 -0.39,-1.01 -0.23,-0.26 -0.38,-0.61 -0.38,-0.99 0,-0.83 0.67,-1.5 1.5,-1.5H16c2.76,0 5,-2.24 5,-5 0,-4.42 -4.03,-8 -9,-8zM6.5,12c-0.83,0 -1.5,-0.67 -1.5,-1.5S5.67,9 6.5,9 8,9.67 8,10.5 7.33,12 6.5,12zM9.5,8C8.67,8 8,7.33 8,6.5S8.67,5 9.5,5s1.5,0.67 1.5,1.5S10.33,8 9.5,8zM14.5,8c-0.83,0 -1.5,-0.67 -1.5,-1.5S13.67,5 14.5,5s1.5,0.67 1.5,1.5S15.33,8 14.5,8zM17.5,12c-0.83,0 -1.5,-0.67 -1.5,-1.5S16.67,9 17.5,9s1.5,0.67 1.5,1.5 -0.67,1.5 -1.5,1.5z")
    }
    private val history by lazy {
        icon("History", "M13,3c-4.97,0 -9,4.03 -9,9L1,12l3.89,3.89 0.07,0.14L9,12L6,12c0,-3.87 3.13,-7 7,-7s7,3.13 7,7 -3.13,7 -7,7c-1.93,0 -3.68,-0.79 -4.94,-2.06l-1.42,1.42C8.27,19.99 10.51,21 13,21c4.97,0 9,-4.03 9,-9s-4.03,-9 -9,-9zM12,8v5l4.28,2.54 0.72,-1.21 -3.5,-2.08L13.5,8L12,8z")
    }
    private val headphones by lazy {
        icon("Headphones", "M12,1c-4.97,0 -9,4.03 -9,9v7c0,1.66 1.34,3 3,3h3v-8H5v-2c0,-3.87 3.13,-7 7,-7s7,3.13 7,7v2h-4v8h3c1.66,0 3,-1.34 3,-3v-7c0,-4.97 -4.03,-9 -9,-9z")
    }
    private val download by lazy {
        icon("Download", "M19,9h-4V3H9v6H5l7,7 7,-7zM5,18v2h14v-2H5z")
    }
    private val tune by lazy {
        icon("Tune", "M3,17v2h6v-2H3zM3,5v2h10V5H3zM13,21v-2h8v-2h-8v-2h-2v6h2zM7,9v2H3v2h4v2h2V9H7zM21,13v-2H11v2h10zM15,9h2V7h4V5h-4V3h-2v6z")
    }
    private val text by lazy {
        icon("Text", "M2.5,4v3h5v12h3V7h5V4H2.5zM21.5,9h-9v3h3v7h3v-7h3V9z")
    }
    private val sidebarRight by lazy {
        icon("ViewSidebar", "M16,20H2V4h14V20zM18,8h4V4h-4V8zM18,20h4v-4h-4V20zM18,14h4v-4h-4V14z")
    }
    private val starBorder by lazy {
        icon("StarBorder", "M22,9.24l-7.19,-0.62L12,2 9.19,8.63 2,9.24l5.46,4.73L5.82,21 12,17.27 18.18,21l-1.63,-7.03L22,9.24zM12,15.4l-3.76,2.27 1,-4.28 -3.32,-2.88 4.38,-0.38L12,6.1l1.71,4.04 4.38,0.38 -3.32,2.88 1,4.28L12,15.4z")
    }
    private val subtitles by lazy {
        icon("Subtitles", "M20,4H4c-1.1,0 -2,0.9 -2,2v12c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V6c0,-1.1 -0.9,-2 -2,-2zM4,12h4v2H4v-2zM14,18H4v-2h10v2zM20,18h-4v-2h4v2zM20,14H10v-2h10v2z")
    }
    private val gridOn by lazy {
        icon("GridOn", "M20,2H4c-1.1,0 -2,0.9 -2,2v16c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V4c0,-1.1 -0.9,-2 -2,-2zM8,20H4v-4h4v4zM8,14H4v-4h4v4zM8,8H4V4h4v4zM14,20h-4v-4h4v4zM14,14h-4v-4h4v4zM14,8h-4V4h4v4zM20,20h-4v-4h4v4zM20,14h-4v-4h4v4zM20,8h-4V4h4v4z")
    }
    private val arrowDownward by lazy {
        icon(
            "ArrowDownward",
            "M20,12l-1.41,-1.41L13,16.17V4h-2v12.17l-5.58,-5.59L4,12l8,8 8,-8z",
        )
    }
    private val altRoute by lazy {
        icon(
            "AltRoute",
            "m9.78 11.16-1.42 1.42a7.282 7.282 0 0 1-1.79-2.94l1.94-.49c.32.89.77 1.5 1.27 2.01zM11 6 7 2 3 6h3.02c.02.81.08 1.54.19 2.17l1.94-.49C8.08 7.2 8.03 6.63 8.02 6H11zm10 0-4-4-4 4h2.99c-.1 3.68-1.28 4.75-2.54 5.88-.5.44-1.01.92-1.45 1.55-.34-.49-.73-.88-1.13-1.24L9.46 13.6c.93.85 1.54 1.54 1.54 3.4v5h2v-5c0-2.02.71-2.66 1.79-3.63 1.38-1.24 3.08-2.78 3.2-7.37H21z",
        )
    }
    private val sensors by lazy {
        icon(
            "Sensors",
            "M7.76 16.24C6.67 15.16 6 13.66 6 12s.67-3.16 1.76-4.24l1.42 1.42C8.45 9.9 8 10.9 8 12c0 1.1.45 2.1 1.17 2.83l-1.41 1.41zm8.48 0C17.33 15.16 18 13.66 18 12s-.67-3.16-1.76-4.24l-1.42 1.42C15.55 9.9 16 10.9 16 12c0 1.1-.45 2.1-1.17 2.83l1.41 1.41zM12 10c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm8 2c0 2.21-.9 4.21-2.35 5.65l1.42 1.42C20.88 17.26 22 14.76 22 12s-1.12-5.26-2.93-7.07l-1.42 1.42A7.94 7.94 0 0 1 20 12zM6.35 6.35 4.93 4.93C3.12 6.74 2 9.24 2 12s1.12 5.26 2.93 7.07l1.42-1.42C4.9 16.21 4 14.21 4 12s.9-4.21 2.35-5.65z",
        )
    }
    private val powerSettingsNew by lazy {
        icon(
            "PowerSettingsNew",
            "M13 3h-2v10h2V3zm4.83 2.17-1.42 1.42A6.92 6.92 0 0 1 19 12c0 3.87-3.13 7-7 7A6.995 6.995 0 0 1 7.58 6.58L6.17 5.17A8.932 8.932 0 0 0 3 12a9 9 0 0 0 18 0c0-2.74-1.23-5.18-3.17-6.83z",
        )
    }
    private val sync by lazy {
        icon(
            "Sync",
            "M12,4L12,1L8,5l4,4L12,6c3.31,0 6,2.69 6,6 0,1.01 -0.25,1.97 -0.7,2.8l1.46,1.46C19.54,15.03 20,13.57 20,12c0,-4.42 -3.58,-8 -8,-8zM12,18c-3.31,0 -6,-2.69 -6,-6 0,-1.01 0.25,-1.97 0.7,-2.8L5.24,7.74C4.46,8.97 4,10.43 4,12c0,4.42 3.58,8 8,8v3l4,-4 -4,-4v3z",
        )
    }
    private val swapVert by lazy {
        icon(
            "SwapVert",
            "M16,17.01V10h-2v7.01h-3L15,21l4,-3.99h-3zM9,3L5,6.99h3V14h2V6.99h3L9,3z",
        )
    }
    private val fullscreen by lazy { icon("Fullscreen", "M7,14H5v5h5v-2H7v-3zM5,10h2V7h3V5H5v5zM17,17h-3v2h5v-5h-2v3zM14,5v2h3v3h2V5h-5z") }
    private val closeFullscreen by lazy { icon("CloseFullscreen", "M5,16h3v3h2v-5H5v2zM14,5v5h5V8h-3V5h-2zM5,8v2h5V5H8v3H5zM16,16h3v-2h-5v5h2v-3z") }
    private val speed by lazy { icon("Speed", "M20.38,8.57l-1.23,1.85A8,8 0,0 1,20,14a8,8 0,0 1,-.84,3.55H4.84A8,8 0,0 1,15.58,6.85l1.85,-1.23A10,10 0,0 0,2,14a10,10 0,0 0,1.43,5.15h17.14A10,10 0,0 0,20.38,8.57zM10.59,12.59a2,2 0,1 0,2.82,2.82L19,5l-8.41,7.59z") }
    private val openInFull by lazy {
        icon(
            "OpenInFull",
            "M21,11l0,-8l-8,0l3.29,3.29l-10,10l-3.29,-3.29l0,8l8,0l-3.29,-3.29l10,-10z",
        )
    }
    private val openInNew by lazy {
        icon(
            "OpenInNew",
            "M19,19H5V5h7V3H5c-1.11,0 -2,0.9 -2,2v14c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2v-7h-2v7zM14,3v2h3.59l-9.83,9.83 1.41,1.41L19,6.41V10h2V3h-7z",
        )
    }
    private val skipPrevious by lazy { icon("SkipPrevious", "M6,6h2v12L6,18zM9.5,12l8.5,6L18,6z") }
    private val skipNext by lazy { icon("SkipNext", "M6,18l8.5,-6L6,6v12zM16,6v12h2V6h-2z") }
    private val fastRewind by lazy { icon("FastRewind", "M11,18V6l-8.5,6 8.5,6zM11.5,12l8.5,6V6l-8.5,6z") }
    private val fastForward by lazy { icon("FastForward", "M4,18l8.5,-6L4,6v12zM13,6v12l8.5,-6L13,6z") }
    private val barChart by lazy { icon("BarChart", "M5,9.2h3V19H5zM10.6,5h2.8v14h-2.8zM16.2,13H19v6h-2.8z") }
    private val smartphone by lazy {
        icon("Smartphone", "M17,1.01L7,1c-1.1,0 -2,0.9 -2,2v18c0,1.1 0.9,2 2,2h10c1.1,0 2,-0.9 2,-2V3c0,-1.1 -0.9,-1.99 -2,-1.99zM17,19H7V5h10v14z")
    }
    private val qrCode by lazy {
        icon(
            "QrCode",
            "M3,11h8V3H3V11zM5,5h4v4H5V5z",
            "M3,21h8v-8H3V21zM5,15h4v4H5V15z",
            "M13,3v8h8V3H13zM19,9h-4V5h4V9z",
            "M19,19h2v2h-2zM13,13h2v2h-2zM15,15h2v2h-2zM13,17h2v2h-2zM15,19h2v2h-2zM17,17h2v2h-2zM17,13h2v2h-2zM19,15h2v2h-2z",
        )
    }
    private val qrCodeScanner by lazy {
        icon(
            "QrCodeScanner",
            "M9.5,6.5v3h-3v-3H9.5M11,5H5v6h6V5L11,5zM9.5,14.5v3h-3v-3H9.5M11,13H5v6h6V13L11,13zM17.5,6.5v3h-3v-3H17.5M19,5h-6v6h6V5L19,5z",
            "M13,13h1.5v1.5H13V13zM14.5,14.5H16V16h-1.5V14.5zM16,13h1.5v1.5H16V13zM13,16h1.5v1.5H13V16zM14.5,17.5H16V19h-1.5V17.5zM16,16h1.5v1.5H16V16zM17.5,14.5H19V16h-1.5V14.5zM17.5,17.5H19V19h-1.5V17.5z",
            "M22,7h-2V4h-3V2h5V7zM22,22v-5h-2v3h-3v2H22zM2,22h5v-2H4v-3H2V22zM2,2v5h2V4h3V2H2z",
        )
    }
    private val lyrics by lazy {
        icon(
            "Lyrics",
            "M14,9c0,-2.04 1.24,-3.79 3,-4.57V4c0,-1.1 -0.9,-2 -2,-2H4C2.9,2 2.01,2.9 2.01,4L2,22l4,-4h9c1.1,0 2,-0.9 2,-2v-2.42C15.24,12.8 14,11.05 14,9zM10,14H6v-2h4v2zM13,11H6V9h7v2zM13,8H6V6h7v2z",
            "M20,6.18C19.69,6.07 19.35,6 19,6c-1.66,0 -3,1.34 -3,3c0,1.66 1.34,3 3,3s3,-1.34 3,-3V3h2V1h-4v5.18z",
        )
    }
    private val lyricsOutlined by lazy {
        icon(
            "LyricsOutlined",
            "M6,6h7v2H6zM6,12h4v2H6zM6,9h7v2H6z",
            "M15,11.97V16H6l-2,2V4h11v2.03c0.52,-0.69 1.2,-1.25 2,-1.6V4c0,-1.1 -0.9,-2 -2,-2H4C2.9,2 2.01,2.9 2.01,4L2,22l4,-4h9c1.1,0 2,-0.9 2,-2v-2.42C16.2,13.22 15.52,12.66 15,11.97z",
            "M20,6.18C19.69,6.07 19.35,6 19,6c-1.66,0 -3,1.34 -3,3c0,1.66 1.34,3 3,3s3,-1.34 3,-3V3h2V1h-4v5.18z",
        )
    }
    private val logout by lazy {
        icon("Logout", "M17,7l-1.41,1.41L18.17,11H8v2h10.17l-2.58,2.58L17,17l5,-5zM4,5h8V3H4c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h8v-2H4V5z")
    }
    private val repeatAll by lazy { icon("Repeat", "M7,7h10v3l4,-4 -4,-4v3H5v6h2V7zM17,17H7v-3l-4,4 4,4v-3h12v-6h-2v4z") }
    private val repeatOne by lazy {
        icon("RepeatOne", "M7,7h10v3l4,-4 -4,-4v3H5v6h2V7zM17,17H7v-3l-4,4 4,4v-3h12v-6h-2v4zM13,15V9h-1l-2,1v1h1.5v4H13z")
    }
    private val shuffle by lazy {
        icon("Shuffle", "M10.59,9.17L5.41,4 4,5.41l5.17,5.17 1.42,-1.41zM14.5,4l2.04,2.04L4,18.59 5.41,20 17.96,7.46 20,9.5V4h-5.5zM14.83,13.41l-1.41,1.41 3.13,3.13L14.5,20H20v-5.5l-2.04,2.04 -3.13,-3.13z")
    }
    private val photoCamera by lazy {
        icon(
            "PhotoCamera",
            "M12,12m-3.2,0a3.2,3.2 0,1 1,6.4 0a3.2,3.2 0,1 1,-6.4 0",
            "M9,2L7.17,4L4,4c-1.1,0 -2,0.9 -2,2v12c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2L22,6c0,-1.1 -0.9,-2 -2,-2h-3.17L15,2L9,2zM12,17c-2.76,0 -5,-2.24 -5,-5s2.24,-5 5,-5 5,2.24 5,5 -2.24,5 -5,5z",
        )
    }
    private val radioUnchecked by lazy {
        icon(
            "RadioButtonUnchecked",
            "M12,2C6.48,2 2,6.48 2,12s4.48,10 10,10 10,-4.48 10,-10S17.52,2 12,2zM12,20c-4.42,0 -8,-3.58 -8,-8s3.58,-8 8,-8 8,3.58 8,8 -3.58,8 -8,8z",
        )
    }
    private val circle by lazy {
        icon(
            "Circle",
            "M12,2C6.47,2 2,6.47 2,12s4.47,10 10,10 10,-4.47 10,-10S17.53,2 12,2z",
        )
    }
    private val visibilityOff by lazy {
        icon(
            "VisibilityOff",
            "M12,7c2.76,0 5,2.24 5,5 0,0.65 -0.13,1.26 -0.36,1.83l2.92,2.92c1.51,-1.26 2.7,-2.89 3.43,-4.75 -1.73,-4.39 -6,-7.5 -11,-7.5 -1.4,0 -2.74,0.25 -3.98,0.7l2.16,2.16C10.74,7.13 11.35,7 12,7zM2,4.27l2.28,2.28 0.46,0.46C3.08,8.3 1.78,10.02 1,12c1.73,4.39 6,7.5 11,7.5 1.55,0 3.03,-0.3 4.38,-0.84l0.42,0.42L19.73,22 21,20.73 3.27,3 2,4.27zM7.53,9.8l1.55,1.55c-0.05,0.21 -0.08,0.43 -0.08,0.65 0,1.66 1.34,3 3,3 0.22,0 0.44,-0.03 0.65,-0.08l1.55,1.55c-0.67,0.33 -1.41,0.53 -2.2,0.53 -2.76,0 -5,-2.24 -5,-5 0,-0.79 0.2,-1.53 0.53,-2.2zM11.84,9.02l3.15,3.15 0.02,-0.16c0,-1.66 -1.34,-3 -3,-3l-0.17,0.01z",
        )
    }
    private val videoLibrary by lazy {
        icon(
            "VideoLibrary",
            "M4,6L2,6v14c0,1.1 0.9,2 2,2h14v-2L4,20L4,6zM20,2L8,2c-1.1,0 -2,0.9 -2,2v12c0,1.1 0.9,2 2,2h12c1.1,0 2,-0.9 2,-2L22,4c0,-1.1 -0.9,-2 -2,-2zM12,14.5v-9l6,4.5 -6,4.5z",
        )
    }
    private val replay10 by lazy {
        icon(
            "Replay10",
            "M11.99,5V1l-5,5l5,5V7c3.31,0 6,2.69 6,6s-2.69,6 -6,6s-6,-2.69 -6,-6h-2c0,4.42 3.58,8 8,8s8,-3.58 8,-8S16.41,5 11.99,5z",
            "M10.89,16h-0.85v-3.26l-1.01,0.31v-0.69l1.77,-0.63h0.09V16z",
            "M15.17,14.24c0,0.32 -0.03,0.6 -0.1,0.82s-0.17,0.42 -0.29,0.57s-0.28,0.26 -0.45,0.33s-0.37,0.1 -0.59,0.1s-0.41,-0.03 -0.59,-0.1s-0.33,-0.18 -0.46,-0.33s-0.23,-0.34 -0.3,-0.57s-0.11,-0.5 -0.11,-0.82V13.5c0,-0.32 0.03,-0.6 0.1,-0.82s0.17,-0.42 0.29,-0.57s0.28,-0.26 0.45,-0.33s0.37,-0.1 0.59,-0.1s0.41,0.03 0.59,0.1c0.18,0.07 0.33,0.18 0.46,0.33s0.23,0.34 0.3,0.57s0.11,0.5 0.11,0.82V14.24zM14.32,13.38c0,-0.19 -0.01,-0.35 -0.04,-0.48s-0.07,-0.23 -0.12,-0.31s-0.11,-0.14 -0.19,-0.17s-0.16,-0.05 -0.25,-0.05s-0.18,0.02 -0.25,0.05s-0.14,0.09 -0.19,0.17s-0.09,0.18 -0.12,0.31s-0.04,0.29 -0.04,0.48v0.97c0,0.19 0.01,0.35 0.04,0.48s0.07,0.24 0.12,0.32s0.11,0.14 0.19,0.17s0.16,0.05 0.25,0.05s0.18,-0.02 0.25,-0.05s0.14,-0.09 0.19,-0.17s0.09,-0.19 0.11,-0.32s0.04,-0.29 0.04,-0.48V13.38z",
        )
    }
    private val forward10 by lazy {
        icon(
            "Forward10",
            "M18,13c0,3.31 -2.69,6 -6,6s-6,-2.69 -6,-6s2.69,-6 6,-6v4l5,-5l-5,-5v4c-4.42,0 -8,3.58 -8,8c0,4.42 3.58,8 8,8s8,-3.58 8,-8H18z",
            "M10.86,15.94l0,-4.27l-0.09,0l-1.77,0.63l0,0.69l1.01,-0.31l0,3.26z",
            "M12.25,13.44v0.74c0,1.9 1.31,1.82 1.44,1.82c0.14,0 1.44,0.09 1.44,-1.82v-0.74c0,-1.9 -1.31,-1.82 -1.44,-1.82C13.55,11.62 12.25,11.53 12.25,13.44zM14.29,13.32v0.97c0,0.77 -0.21,1.03 -0.59,1.03c-0.38,0 -0.6,-0.26 -0.6,-1.03v-0.97c0,-0.75 0.22,-1.01 0.59,-1.01C14.07,12.3 14.29,12.57 14.29,13.32z",
        )
    }
    private val touchApp by lazy {
        icon(
            "TouchApp",
            "M9,11.24V7.5C9,6.12 10.12,5 11.5,5S14,6.12 14,7.5v3.74c1.21,-0.81 2,-2.18 2,-3.74C16,5.01 13.99,3 11.5,3S7,5.01 7,7.5C7,9.06 7.79,10.43 9,11.24zM18.84,15.87l-4.54,-2.26c-0.17,-0.07 -0.35,-0.11 -0.54,-0.11H13v-6C13,6.67 12.33,6 11.5,6S10,6.67 10,7.5v10.74c-3.6,-0.76 -3.54,-0.75 -3.67,-0.75c-0.31,0 -0.59,0.13 -0.79,0.33l-0.79,0.8l4.94,4.94C9.96,23.83 10.34,24 10.75,24h6.79c0.75,0 1.33,-0.55 1.44,-1.28l0.75,-5.27c0.01,-0.07 0.02,-0.14 0.02,-0.2C19.75,16.63 19.37,16.09 18.84,15.87z",
        )
    }
    private val keyboard by lazy {
        icon(
            "Keyboard",
            "M20,5L4,5c-1.1,0 -1.99,0.9 -1.99,2L2,17c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2L22,7c0,-1.1 -0.9,-2 -2,-2zM11,8h2v2h-2L11,8zM11,11h2v2h-2v-2zM8,8h2v2L8,10L8,8zM8,11h2v2L8,13v-2zM7,13L5,13v-2h2v2zM7,10L5,10L5,8h2v2zM16,17L8,17v-2h8v2zM16,13h-2v-2h2v2zM16,10h-2L14,8h2v2zM19,13h-2v-2h2v2zM19,10h-2L17,8h2v2z",
        )
    }
    private val filterList by lazy {
        icon(
            "FilterList",
            "M10,18h4v-2h-4v2zM3,6v2h18L21,6L3,6zM6,13h12v-2L6,11v2z",
        )
    }
    private val link by lazy {
        icon(
            "Link",
            "M3.9,12c0,-1.71 1.39,-3.1 3.1,-3.1h4L11,7L7,7c-2.76,0 -5,2.24 -5,5s2.24,5 5,5h4v-1.9L7,15.1c-1.71,0 -3.1,-1.39 -3.1,-3.1zM8,13h8v-2L8,11v2zM17,7h-4v1.9h4c1.71,0 3.1,1.39 3.1,3.1s-1.39,3.1 -3.1,3.1h-4L13,17h4c2.76,0 5,-2.24 5,-5s-2.24,-5 -5,-5z",
        )
    }
    private val pictureInPicture by lazy {
        icon(
            "PictureInPictureAlt",
            "M19,11h-8v6h8v-6zM23,19L23,4.98C23,3.88 22.1,3 21,3L3,3c-1.1,0 -2,0.88 -2,1.98L1,19c0,1.1 0.9,2 2,2h18c1.1,0 2,-0.9 2,-2zM21,19.02L3,19.02L3,4.97h18v14.05z",
        )
    }
    private val extension by lazy {
        icon(
            "Extension",
            "M20.5,11H19V7c0,-1.1 -0.9,-2 -2,-2h-4V3.5C13,2.12 11.88,1 10.5,1S8,2.12 8,3.5V5H4c-1.1,0 -1.99,0.9 -1.99,2v3.8H3.5c1.49,0 2.7,1.21 2.7,2.7s-1.21,2.7 -2.7,2.7H2V20c0,1.1 0.9,2 2,2h3.8v-1.5c0,-1.49 1.21,-2.7 2.7,-2.7 1.49,0 2.7,1.21 2.7,2.7V22H17c1.1,0 2,-0.9 2,-2v-4h1.5c1.38,0 2.5,-1.12 2.5,-2.5S21.88,11 20.5,11z",
        )
    }
    private val contentCut by lazy {
        icon(
            "ContentCut",
            "M9.64,7.64c0.23,-0.5 0.36,-1.05 0.36,-1.64 0,-2.21 -1.79,-4 -4,-4S2,3.79 2,6s1.79,4 4,4c0.59,0 1.14,-0.13 1.64,-0.36L10,12l-2.36,2.36C7.14,14.13 6.59,14 6,14c-2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4c0,-0.59 -0.13,-1.14 -0.36,-1.64L12,14l7,7h3v-1L9.64,7.64zM6,8c-1.1,0 -2,-0.89 -2,-2s0.9,-2 2,-2 2,0.89 2,2 -0.9,2 -2,2zM6,20c-1.1,0 -2,-0.89 -2,-2s0.9,-2 2,-2 2,0.89 2,2 -0.9,2 -2,2zM12,12.5c-0.28,0 -0.5,-0.22 -0.5,-0.5s0.22,-0.5 0.5,-0.5 0.5,0.22 0.5,0.5 -0.22,0.5 -0.5,0.5zM19,3l-6,6 2,2 7,-7L22,3z",
        )
    }
    private val dns by lazy {
        icon(
            "Dns",
            "M20,13H4c-0.55,0 -1,0.45 -1,1v6c0,0.55 0.45,1 1,1h16c0.55,0 1,-0.45 1,-1v-6c0,-0.55 -0.45,-1 -1,-1zM7,19c-1.1,0 -2,-0.9 -2,-2s0.9,-2 2,-2 2,0.9 2,2 -0.9,2 -2,2zM20,3H4c-0.55,0 -1,0.45 -1,1v6c0,0.55 0.45,1 1,1h16c0.55,0 1,-0.45 1,-1V4c0,-0.55 -0.45,-1 -1,-1zM7,9c-1.1,0 -2,-0.9 -2,-2s0.9,-2 2,-2 2,0.9 2,2 -0.9,2 -2,2z",
        )
    }
    private val shield by lazy {
        icon(
            "Shield",
            "M12,1L3,5v6c0,5.55 3.84,10.74 9,12 5.16,-1.26 9,-6.45 9,-12V5l-9,-4z",
        )
    }
    private val autoAwesome by lazy {
        icon(
            "AutoAwesome",
            "M19,9l1.25,-2.75L23,5l-2.75,-1.25L19,1l-1.25,2.75L15,5l2.75,1.25L19,9zM11.5,9.5L9,4 6.5,9.5 1,12l5.5,2.5L9,20l2.5,-5.5L17,12l-5.5,-2.5zM19,15l-1.25,2.75L15,19l2.75,1.25L19,23l1.25,-2.75L23,19l-2.75,-1.25L19,15z",
        )
    }
    private val cropSquare by lazy {
        icon(
            "CropSquare",
            "M18,4L6,4c-1.1,0 -2,0.9 -2,2v12c0,1.1 0.9,2 2,2h12c1.1,0 2,-0.9 2,-2L20,6c0,-1.1 -0.9,-2 -2,-2zM18,18L6,18L6,6h12v12z",
        )
    }
    private val filterNone by lazy {
        icon(
            "FilterNone",
            "M3,5L1,5v16c0,1.1 0.9,2 2,2h16v-2L3,21L3,5zM21,1L7,1c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2L23,3c0,-1.1 -0.9,-2 -2,-2zM21,17L7,17L7,3h14v14z",
        )
    }
    private val toggleOn by lazy {
        icon(
            "ToggleOn",
            "M17,7L7,7c-2.76,0 -5,2.24 -5,5s2.24,5 5,5h10c2.76,0 5,-2.24 5,-5s-2.24,-5 -5,-5zM17,15c-1.66,0 -3,-1.34 -3,-3s1.34,-3 3,-3 3,1.34 3,3 -1.34,3 -3,3z",
        )
    }
    private val tv by lazy {
        icon(
            "Tv",
            "M21,3L3,3c-1.1,0 -2,0.9 -2,2v12c0,1.1 0.9,2 2,2h5v2h8v-2h5c1.1,0 1.99,-0.9 1.99,-2L23,5c0,-1.1 -0.9,-2 -2,-2zM21,17L3,17L3,5h18v12z",
        )
    }
    private val wifi by lazy {
        icon(
            "Wifi",
            "M1,9l2,2c4.97,-4.97 13.03,-4.97 18,0l2,-2C16.93,2.93 7.08,2.93 1,9zM9,17l3,3 3,-3c-1.65,-1.66 -4.34,-1.66 -6,0zM5,13l2,2c2.76,-2.76 7.24,-2.76 10,0l2,-2C15.14,9.14 8.87,9.14 5,13z",
        )
    }
    private val remove by lazy { icon("Remove", "M19,13H5v-2h14v2z") }
    private val darkMode by lazy {
        icon(
            "DarkMode",
            "M12,3c-4.97,0 -9,4.03 -9,9s4.03,9 9,9s9,-4.03 9,-9c0,-0.46 -0.04,-0.92 -0.1,-1.36c-0.98,1.37 -2.58,2.26 -4.4,2.26c-2.98,0 -5.4,-2.42 -5.4,-5.4c0,-1.81 0.89,-3.42 2.26,-4.4C12.92,3.04 12.46,3 12,3L12,3z",
        )
    }
    private val chat by lazy {
        icon(
            "Chat",
            "M20,2L4,2c-1.1,0 -1.99,0.9 -1.99,2L2,22l4,-4h14c1.1,0 2,-0.9 2,-2L22,4c0,-1.1 -0.9,-2 -2,-2zM6,9h12v2L6,11L6,9zM14,14L6,14v-2h8v2zM18,8L6,8L6,6h12v2z",
        )
    }
    private val chatOutlined by lazy {
        icon(
            "ChatOutlined",
            "M4,4h16v12L5.17,16L4,17.17V4zM4,2c-1.1,0 -1.99,0.9 -1.99,2L2,22l4,-4h14c1.1,0 2,-0.9 2,-2L22,4c0,-1.1 -0.9,-2 -2,-2L4,2zM6,12h8v2L6,14v-2zM6,9h12v2L6,11L6,9zM6,6h12v2L6,8L6,6z",
        )
    }
    private val graphicEq by lazy {
        icon(
            "GraphicEq",
            "M7 18h2V6H7v12zm4 4h2V2h-2v20zm-8-8h2v-4H3v4zm12 4h2V6h-2v12zm4-8v4h2v-4h-2z",
        )
    }
    private val speaker by lazy {
        icon(
            "Speaker",
            "M17 2H7c-1.1 0-2 .9-2 2v16c0 1.1 .9 1.99 2 1.99L17 22c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-5 2c1.1 0 2 .9 2 2s-.9 2-2 2c-1.11 0-2-.9-2-2s.89-2 2-2zm0 16c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5zm0-8c-1.66 0-3 1.34-3 3s1.34 3 3 3 3-1.34 3-3-1.34-3-3-3z",
        )
    }
    private val translate by lazy {
        icon(
            "Translate",
            "M12.87 15.07l-2.54-2.51 .03-.03c1.74-1.94 2.98-4.17 3.71-6.53H17V4h-7V2H8v2H1v1.99h11.17C11.5 7.92 10.44 9.75 9 11.35 8.07 10.32 7.3 9.19 6.69 8h-2c.73 1.63 1.73 3.17 2.98 4.56l-5.09 5.02L4 19l5-5 3.11 3.11 .76-2.04zM18.5 10h-2L12 22h2l1.12-3h4.75L21 22h2l-4.5-12zm-2.62 7l1.62-4.33L19.12 17h-3.24z",
        )
    }
    private val undo by lazy {
        icon(
            "Undo",
            "M12.5,8c-2.65,0 -5.05,0.99 -6.9,2.6L2,7v9h9l-3.62,-3.62c1.39,-1.16 3.16,-1.88 5.12,-1.88 3.54,0 6.55,2.31 7.6,5.5l2.37,-0.78C21.08,11.03 17.15,8 12.5,8z",
        )
    }
    private val dragHandle by lazy {
        icon(
            "DragHandle",
            "M20,9H4v2h16V9zM4,15h16v-2H4v2z",
        )
    }
    private val dot by lazy { icon("Dot", "M12,12m-4,0a4,4 0,1 0,8 0a4,4 0,1 0,-8 0") }
    private val myLocation by lazy {
        icon(
            "MyLocation",
            "M12,8c-2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4 -1.79,-4 -4,-4zM20.94,11c-0.46,-4.17 -3.77,-7.48 -7.94,-7.94L13,1h-2v2.06C6.83,3.52 3.52,6.83 3.06,11L1,11v2h2.06c0.46,4.17 3.77,7.48 7.94,7.94L11,23h2v-2.06c4.17,-0.46 7.48,-3.77 7.94,-7.94L23,13v-2h-2.06zM12,19c-3.87,0 -7,-3.13 -7,-7s3.13,-7 7,-7 7,3.13 7,7 -3.13,7 -7,7z",
        )
    }

    private fun icon(name: String, vararg paths: String): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
            .apply {
                for (path in paths) {
                    addPath(PathParser().parsePathString(path).toNodes(), fill = SolidColor(Color.Black))
                }
            }
            .build()

    private fun appIcon(name: String, vararg paths: String): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 20f, 20f)
            .apply {
                for (path in paths) {
                    addPath(PathParser().parsePathString(path).toNodes(), fill = SolidColor(Color.Black))
                }
            }
            .build()
}

// MARK: - Keys

/// A key Compose can save: the value itself where it is a string or a
/// number, else its text.
object BernKey {
    fun of(value: Any?): Any = when (value) {
        is String, is Long, is Int, is Double, is Boolean -> value
        null -> "null"
        else -> value.toString()
    }
}
// @bern:wear-icons-end

// MARK: - Text and labels

/// An icon and a title; with `fontSize` the icon is set at that size too.
/// `iconOnly` shows the icon alone, the title its accessible name.
@Composable
fun BernLabel(
    title: String,
    icon: ImageVector?,
    style: TextStyle,
    fontSize: Float? = null,
    iconOnly: Boolean = false,
    color: BernColor? = null,
) {
    // The icon follows the text's size, as a symbol does, and so does the
    // room between them (0.6 of it, 4 to 12).
    val points = fontSize ?: style.fontSize.takeIf { it.isSp }?.value
    val iconModifier = if (points != null) Modifier.size(bernIconSize(points)) else Modifier
    val tintColor = color?.let { bernPalette().color(it) }
    val body: @Composable () -> Unit = {
        if (iconOnly && icon != null) {
            Icon(icon, contentDescription = title, modifier = iconModifier)
        } else {
            val gap = points?.let { (it * 0.6f).coerceIn(4f, 12f).dp } ?: 8.dp
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                if (icon != null) Icon(icon, contentDescription = null, modifier = iconModifier)
                Text(title, style = if (fontSize != null) style.copy(fontSize = fontSize.sp) else style)
            }
        }
    }
    if (tintColor != null) {
        CompositionLocalProvider(LocalContentColor provides tintColor) { body() }
    } else {
        body()
    }
}

// MARK: - Buttons

enum class BernProminence { Standard, Prominent, Plain }

// @bern:wear-skip-start
/// A Material button; `shape` a capsule of its own height, `fill` across
/// its container.
@Composable
fun BernButton(
    label: String,
    icon: ImageVector?,
    prominence: BernProminence,
    destructive: Boolean = false,
    enabled: Boolean = true,
    style: BernStyle? = null,
    shape: BernShape? = null,
    fill: Boolean = false,
    modifier: Modifier = Modifier,
    onDoubleTap: (() -> Unit)? = null,
    repeat: Boolean = false,
    repeatDelayMs: Long = 350L,
    repeatIntervalMs: Long = 100L,
    onClick: () -> Unit,
) {
    val textStyle = when (style?.size) {
        BernControlSize.Small -> MaterialTheme.typography.labelMedium
        BernControlSize.Large -> MaterialTheme.typography.titleMedium
        BernControlSize.ExtraLarge -> MaterialTheme.typography.titleLarge
        else -> MaterialTheme.typography.labelLarge
    }
    val content: @Composable RowScope.() -> Unit = {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(label, style = textStyle, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    val error = MaterialTheme.colorScheme.error
    var padding = if (style?.size != null) style.insets else ButtonDefaults.ContentPadding
    val height = shape?.height
    if (height != null) padding = PaddingValues(horizontal = 16.dp, vertical = 0.dp)
    val form = if (shape?.capsule == true) CircleShape else ButtonDefaults.shape
    var sized = modifier.bernDoubleTap(enabled, onClick, onDoubleTap).bernTelevisionFocus(form)
    if (fill) sized = sized.fillMaxWidth()
    if (height != null) sized = sized.height(height)
    sized = sized.bernRepeat(enabled, repeat, repeatDelayMs, repeatIntervalMs, onClick)
    val material: @Composable (Modifier, MutableInteractionSource?) -> Unit = { modifier, interaction ->
        when (prominence) {
            BernProminence.Prominent -> Button(
                onClick, modifier, enabled,
                shape = form,
                colors = if (destructive) ButtonDefaults.buttonColors(containerColor = error) else ButtonDefaults.buttonColors(),
                contentPadding = padding,
                interactionSource = interaction,
                content = content,
            )
            BernProminence.Plain -> TextButton(
                onClick, modifier, enabled,
                shape = form,
                colors = if (destructive) ButtonDefaults.textButtonColors(contentColor = error) else ButtonDefaults.textButtonColors(),
                contentPadding = padding,
                interactionSource = interaction,
                content = content,
            )
            BernProminence.Standard -> FilledTonalButton(
                onClick, modifier, enabled,
                shape = form,
                colors = if (destructive) ButtonDefaults.filledTonalButtonColors(contentColor = error) else ButtonDefaults.filledTonalButtonColors(),
                contentPadding = padding,
                interactionSource = interaction,
                content = content,
            )
        }
    }
    if (style == null) {
        material(sized, null)
    } else {
        BernStyledButton(style, enabled, sized, onClick, material, content)
    }
}

/// An icon button named by `label`. With a `diameter` it is a round tonal
/// button of that size, `prominent` a filled one, `plain` has no
/// container; `iconSize` sets its icon at that many points.
@Composable
fun BernIconButton(
    label: String,
    icon: ImageVector?,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    style: BernStyle? = null,
    iconSize: Float? = null,
    diameter: Dp? = null,
    prominence: BernProminence = BernProminence.Standard,
    iconProgress: Double? = null,
    badgeIcon: ImageVector? = null,
    badgeVisible: Boolean = true,
    color: BernColor? = null,
    repeat: Boolean = false,
    repeatDelayMs: Long = 350L,
    repeatIntervalMs: Long = 100L,
    onClick: () -> Unit,
) {
    val iconModifier = if (iconSize != null) Modifier.size(bernIconSize(iconSize)) else Modifier
    val tintColor = color?.let { bernPalette().color(it) }
    val glyph: @Composable () -> Unit = {
        val draw: @Composable () -> Unit = {
            if (iconProgress == null && badgeIcon == null) {
                Icon(icon ?: BernIcons.get(""), contentDescription = label, modifier = iconModifier)
            } else {
                BernIconGlyph(icon ?: BernIcons.get(""), label, iconSize?.let(::bernIconSize) ?: 24.dp,
                    iconProgress, badgeIcon, badgeVisible)
            }
        }
        if (tintColor != null) {
            CompositionLocalProvider(LocalContentColor provides tintColor) { draw() }
        } else {
            draw()
        }
    }
    val content: @Composable RowScope.() -> Unit = { glyph() }
    val repeating = modifier.bernRepeat(enabled, repeat, repeatDelayMs, repeatIntervalMs, onClick)
    val material: @Composable (Modifier, MutableInteractionSource?) -> Unit = { modifier, interaction ->
        val sized = (if (diameter != null) modifier.size(diameter) else modifier).bernTelevisionFocus(CircleShape)
        when {
            prominence == BernProminence.Prominent ->
                FilledIconButton(onClick = onClick, enabled = enabled, modifier = sized, interactionSource = interaction, content = glyph)
            diameter != null && prominence == BernProminence.Standard ->
                FilledTonalIconButton(onClick = onClick, enabled = enabled, modifier = sized, interactionSource = interaction, content = glyph)
            else -> IconButton(onClick = onClick, enabled = enabled, modifier = sized, interactionSource = interaction, content = glyph)
        }
    }
    if (style == null) {
        material(repeating, null)
    } else {
        // A styled one with a diameter is that size both ways, the icon in
        // its middle, so the style's corner can round it into a circle.
        if (diameter != null) {
            BernStyledButton(style.copy(padding = 0.0), enabled, repeating.size(diameter), onClick, material, content)
        } else {
            BernStyledButton(style, enabled, repeating, onClick, material, content)
        }
    }
}

// @bern:wear-skip-end

/// The native vector is redrawn at full size and clipped, never stretched.
@Composable
internal fun BernIconGlyph(icon: ImageVector, label: String, side: Dp,
    progress: Double?, badge: ImageVector?, badgeVisible: Boolean) {
    val fraction = progress?.takeIf { it.isFinite() }?.coerceIn(0.0, 1.0)?.toFloat() ?: 0f
    Box(Modifier.size(side)) {
        Icon(icon, contentDescription = label, modifier = Modifier.fillMaxSize())
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.matchParentSize().drawWithContent {
                clipRect(bottom = size.height * fraction) { this@drawWithContent.drawContent() }
            })
        if (badge != null && badgeVisible) {
            Icon(badge, contentDescription = null, tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.align(Alignment.BottomEnd).offset(x = side * 0.06f, y = side * 0.06f)
                    .size(side * 0.52f).background(MaterialTheme.colorScheme.background, CircleShape)
                    .padding(side * 0.06f))
        }
    }
}

// MARK: - Inputs

class BernEditingRegion {
    var bounds = Rect.Zero
    val editors = mutableSetOf<Any>()
    var dismiss: () -> Unit = {}
}

class BernEditingRegions {
    val regions = mutableListOf<BernEditingRegion>()
    var origin = Offset.Zero
}

val LocalBernEditingRegions = staticCompositionLocalOf<BernEditingRegions?> { null }
internal val LocalBernEditingAncestors = staticCompositionLocalOf<List<BernEditingRegion>> { emptyList() }

@Composable
fun BernFocusRegion(content: @Composable () -> Unit) {
    val registry = LocalBernEditingRegions.current
    val region = remember { BernEditingRegion() }
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    region.dismiss = { focus.clearFocus(force = true); keyboard?.hide() }
    DisposableEffect(registry, region) {
        registry?.regions?.add(region)
        onDispose { registry?.regions?.remove(region) }
    }
    val ancestors = LocalBernEditingAncestors.current + region
    CompositionLocalProvider(LocalBernEditingAncestors provides ancestors) {
        Box(Modifier.onGloballyPositioned { region.bounds = it.boundsInRoot() }) { content() }
    }
}

@Composable
fun BernWindowDragArea(content: @Composable () -> Unit) {
    val onDrag = LocalBernFloatingWindowDrag.current
    val onFocus = LocalBernFloatingWindowFocus.current
    if (onDrag != null) {
        Box(
            Modifier.pointerInput(onDrag, onFocus) {
                detectDragGestures(
                    onDragStart = { onFocus?.invoke() },
                    onDragEnd = { onDrag(0f, 0f, true) },
                    onDragCancel = { onDrag(0f, 0f, true) },
                ) { change, dragAmount ->
                    change.consume()
                    onDrag(dragAmount.x, dragAmount.y, false)
                }
            },
        ) {
            content()
        }
    } else {
        content()
    }
}

@Composable
internal fun Modifier.bernEditingFocus(): Modifier {
    val regions = LocalBernEditingAncestors.current
    val token = remember { Any() }
    DisposableEffect(regions, token) {
        onDispose {
            regions.forEach { it.editors.remove(token) }
            BernShortcuts.editorFocused(token, false)
        }
    }
    return onFocusChanged { state ->
        regions.forEach { if (state.isFocused) it.editors.add(token) else it.editors.remove(token) }
        BernShortcuts.editorFocused(token, state.isFocused)
    }
}

// Installed on the window root: Initial runs before descendant controls see
// the down event, so consuming it also cancels their click/drag recognizers.
fun Modifier.bernEditingPresses(registry: BernEditingRegions): Modifier =
    onGloballyPositioned { registry.origin = it.positionInRoot() }.pointerInput(registry) {
        awaitPointerEventScope {
            var consuming = false
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                if (!consuming) {
                    val down = event.changes.firstOrNull { it.pressed && !it.previousPressed }
                    if (down != null) {
                        val region = registry.regions.filter { it.editors.isNotEmpty() }
                            .minByOrNull { it.bounds.width * it.bounds.height }
                        if (region != null && !region.bounds.contains(down.position + registry.origin)) {
                            consuming = true
                            region.dismiss()
                        }
                    }
                }
                if (consuming) {
                    event.changes.forEach { it.consume() }
                    if (event.changes.none { it.pressed }) consuming = false
                }
            }
        }
    }

// @bern:wear-skip-start
@Composable
fun BernTextInput(
    value: String,
    onChange: (String) -> Unit,
    label: String,
    prompt: String?,
    kind: String,
    submit: (() -> Unit)?,
    modifier: Modifier = Modifier,
    labelHidden: Boolean = false,
    autoFocus: Boolean = false,
) {
    // `label_hidden`: the label names the field without showing.
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = if (labelHidden) null else ({ Text(label) }),
        placeholder = prompt?.let { { Text(it) } },
        singleLine = kind != "multiline",
        minLines = if (kind == "multiline") 3 else 1,
        maxLines = if (kind == "multiline") 8 else 1,
        visualTransformation = if (kind == "secure") PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(
            keyboardType = if (kind == "secure") KeyboardType.Password else KeyboardType.Text,
            imeAction = if (submit != null && kind != "multiline") ImeAction.Done else ImeAction.Default,
        ),
        keyboardActions = KeyboardActions(onDone = { submit?.invoke() }),
        modifier = modifier.bernEditingFocus().then(bernAutoFocus(autoFocus)).fillMaxWidth().then(
            if (labelHidden) Modifier.semantics { contentDescription = label } else Modifier
        ),
    )
}

/// A field showing text from state whose every edit runs `onChange`: the
/// user's text stands while the field has the focus, so the engine's round
/// trip never moves the caret, and the state's shows again when it leaves.
@Composable
fun BernHeldTextInput(
    value: String,
    onChange: (String) -> Unit,
    label: String,
    prompt: String?,
    kind: String,
    modifier: Modifier = Modifier,
    labelHidden: Boolean = false,
    autoFocus: Boolean = false,
) {
    var held by remember { mutableStateOf<String?>(null) }
    BernTextInput(
        held ?: value,
        { held = it; onChange(it) },
        label,
        prompt,
        kind,
        null,
        modifier.onFocusChanged { if (!it.isFocused) held = null },
        labelHidden,
        autoFocus,
    )
}

// @bern:wear-skip-end

// @bern:wear-skip-start
// MARK: - Tables

/// The headings of a `Table`, as a Material data table's: with a choice,
/// first the box that chooses every row or none.
@Composable
fun BernTableHeadings(chosen: ToggleableState?, chooseAll: (Boolean) -> Unit, headings: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (chosen != null) TriStateCheckbox(state = chosen, onClick = { chooseAll(chosen != ToggleableState.On) })
        headings()
    }
}

/// A heading: its title, and the arrow of the order while the rows are
/// sorted by its column; a tap runs `sort`.
@Composable
fun BernTableHeading(title: String, sorted: Boolean, descending: Boolean, sort: (() -> Unit)?, modifier: Modifier = Modifier) {
    Row(
        modifier
            .then(if (sort != null) Modifier.clickable(onClick = sort) else Modifier)
            .semantics(mergeDescendants = true) { heading() },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            title,
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (sorted) Icon(BernIcons.get(if (descending) "chevron.down" else "chevron.up"), contentDescription = null, modifier = Modifier.size(18.dp))
    }
}

/// A row of a `Table`. With a choice (`chosen` not null) a box comes first
/// that adds the row to it or takes it out. A tap runs the primary action
/// on the row alone, or without one adds or takes it out; a long press
/// opens the row menu over the chosen rows, choosing the row alone first
/// when it is not among them.
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun BernTableRow(
    chosen: Boolean?,
    toggle: (Boolean) -> Unit,
    only: () -> Unit,
    primary: (() -> Unit)?,
    menu: (@Composable ColumnScope.(dismiss: () -> Unit) -> Unit)?,
    modifier: Modifier = Modifier,
    cells: @Composable RowScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .background(if (chosen == true) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                .bernTelevisionFocus(RoundedCornerShape(12.dp))
                .combinedClickable(
                    onClick = {
                        if (primary != null) {
                            only()
                            primary()
                        } else if (chosen != null) {
                            toggle(!chosen)
                        }
                    },
                    onLongClick = if (menu != null) ({
                        if (chosen == false) only()
                        open = true
                    }) else null,
                )
                .heightIn(min = 52.dp)
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (chosen != null) Checkbox(checked = chosen, onCheckedChange = toggle)
            cells()
        }
        if (menu != null) DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            BernPopupContent { Column { menu { open = false } } }
        }
    }
}

// @bern:wear-skip-end

// @bern:wear-skip-start
@Composable
fun BernSearchField(
    value: String,
    onChange: (String) -> Unit,
    prompt: String,
    submit: (() -> Unit)?,
    modifier: Modifier = Modifier,
    width: Dp? = null,
    height: Dp? = null,
    fontSize: Float? = null,
    autoFocus: Boolean = false,
) {
    // A field of its own size stands in the page as it is.
    if (width != null || height != null || fontSize != null) {
        BernSizedSearchField(value, onChange, prompt, submit, modifier, width, height, fontSize, autoFocus)
        return
    }
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        placeholder = { Text(prompt) },
        leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { submit?.invoke() }),
        modifier = modifier.bernEditingFocus().then(bernAutoFocus(autoFocus)).fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
    )
}

@Composable
fun BernSwitch(
    label: String,
    value: Boolean,
    onChange: (Boolean) -> Unit,
    checkbox: Boolean,
    labelHidden: Boolean = false,
    modifier: Modifier = Modifier,
    style: BernStyle? = null,
) {
    val thumbColor = style?.base?.foreground?.let { bernPalette().color(it) }
    val switchColors = if (thumbColor != null) {
        SwitchDefaults.colors(checkedThumbColor = thumbColor)
    } else {
        SwitchDefaults.colors()
    }
    // Without its label shown, the control alone, named by it.
    if (labelHidden) {
        val named = modifier.bernTelevisionFocus(CircleShape).semantics { contentDescription = label }
        if (checkbox) Checkbox(checked = value, onCheckedChange = onChange, modifier = named)
        else Switch(checked = value, onCheckedChange = onChange, modifier = named, colors = switchColors)
        return
    }
    Row(
        modifier
            .fillMaxWidth()
            .bernTelevisionFocus(RoundedCornerShape(12.dp))
            .toggleable(value = value, role = if (checkbox) Role.Checkbox else Role.Switch, onValueChange = onChange)
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (checkbox) {
            Checkbox(checked = value, onCheckedChange = null)
            Spacer(Modifier.width(12.dp))
            Text(label, Modifier.weight(1f))
        } else {
            Text(label, Modifier.weight(1f))
            Switch(checked = value, onCheckedChange = null, colors = switchColors)
        }
    }
}

@Composable
private fun Modifier.bernTelevisionSlider(
    value: Double,
    min: Double,
    max: Double,
    step: Double?,
    vertical: Boolean,
    onChange: (Double) -> Unit,
    onCommit: (() -> Unit)?,
): Modifier {
    if (!BernHost.television) return this
    return this
        .bernTelevisionFocus(RoundedCornerShape(16.dp))
        .onPreviewKeyEvent { event ->
            if (event.type != KeyEventType.KeyDown || max <= min) return@onPreviewKeyEvent false
            val direction = when (event.nativeKeyEvent.keyCode) {
                android.view.KeyEvent.KEYCODE_DPAD_RIGHT -> if (vertical) 0 else 1
                android.view.KeyEvent.KEYCODE_DPAD_LEFT -> if (vertical) 0 else -1
                android.view.KeyEvent.KEYCODE_DPAD_UP -> if (vertical) 1 else 0
                android.view.KeyEvent.KEYCODE_DPAD_DOWN -> if (vertical) -1 else 0
                else -> 0
            }
            if (direction == 0) return@onPreviewKeyEvent false
            val delta = if (step != null && step > 0.0) step else (max - min) / 20.0
            val next = (value + direction * delta).coerceIn(min, max)
            onChange(next)
            onCommit?.invoke()
            true
        }
}

@Composable
fun BernSlider(
    label: String,
    value: Double,
    onChange: (Double) -> Unit,
    min: Double,
    max: Double,
    step: Double?,
    onCommit: (() -> Unit)?,
    minIcon: ImageVector?,
    maxIcon: ImageVector?,
    labelHidden: Boolean = false,
    modifier: Modifier = Modifier,
    onHover: ((Double?) -> Unit)? = null,
    vertical: Boolean = false,
) {
    val steps = if (step != null && step > 0) maxOf(0, Math.round((max - min) / step).toInt() - 1) else 0
    if (vertical) {
        Column(
            modifier.semantics { if (labelHidden) contentDescription = label },
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (!labelHidden) Text(label, style = MaterialTheme.typography.bodyMedium)
            if (maxIcon != null) Icon(maxIcon, contentDescription = null)
            Box(
                Modifier.weight(1f, fill = false),
                contentAlignment = Alignment.Center,
            ) {
                androidx.compose.runtime.CompositionLocalProvider(
                    androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Ltr
                ) {
                    Slider(
                        value = value.toFloat(),
                        onValueChange = { onChange(it.toDouble()) },
                        valueRange = min.toFloat()..max.toFloat(),
                        steps = steps,
                        onValueChangeFinished = onCommit,
                        modifier = Modifier
                            .layout { measurable, constraints ->
                                val fallback = 160.dp.roundToPx()
                                val maxLen = if (constraints.hasBoundedHeight) constraints.maxHeight else fallback
                                val minLen = if (constraints.hasBoundedHeight) constraints.minHeight.coerceAtMost(maxLen) else fallback
                                val placeable = measurable.measure(
                                    Constraints(
                                        minWidth = minLen,
                                        maxWidth = maxLen,
                                        minHeight = constraints.minWidth,
                                        maxHeight = constraints.maxWidth,
                                    )
                                )
                                layout(placeable.height, placeable.width) {
                                    placeable.place(0, placeable.width)
                                }
                            }
                            .graphicsLayer {
                                rotationZ = -90f
                                transformOrigin = TransformOrigin(0f, 0f)
                            }
                            .bernTelevisionSlider(value, min, max, step, true, onChange, onCommit)
                            .bernSliderHover(onHover),
                    )
                }
            }
            if (minIcon != null) Icon(minIcon, contentDescription = null)
        }
        return
    }
    Column(modifier.fillMaxWidth().semantics { if (labelHidden) contentDescription = label }) {
        if (!labelHidden) Text(label, style = MaterialTheme.typography.bodyMedium)
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (minIcon != null) Icon(minIcon, contentDescription = null)
            Slider(
                value = value.toFloat(),
                onValueChange = { onChange(it.toDouble()) },
                valueRange = min.toFloat()..max.toFloat(),
                steps = steps,
                onValueChangeFinished = onCommit,
                modifier = Modifier
                    .weight(1f)
                    .bernTelevisionSlider(value, min, max, step, false, onChange, onCommit)
                    .bernSliderHover(onHover),
            )
            if (maxIcon != null) Icon(maxIcon, contentDescription = null)
        }
    }
}

// @bern:wear-skip-end

// @bern:wear-skip-start
/// A slider showing engine state: dragging moves only the slider, letting
/// go runs `commit` with the new value; keys and accessibility actions
/// commit at once.
@Composable
fun BernControlledSlider(
    label: String,
    value: Double,
    commit: (Double) -> Unit,
    min: Double,
    max: Double,
    step: Double?,
    minIcon: ImageVector?,
    maxIcon: ImageVector?,
    labelHidden: Boolean = false,
    continuous: Boolean = false,
    modifier: Modifier = Modifier,
    onHover: ((Double?) -> Unit)? = null,
    vertical: Boolean = false,
) {
    var preview by remember { mutableStateOf<Double?>(null) }
    BernSlider(
        label, preview ?: value, { preview = it; if (continuous) commit(it) }, min, max, step,
        { preview?.let(commit); preview = null },
        minIcon, maxIcon, labelHidden, modifier, onHover, vertical,
    )
}

@Composable
fun BernColorPicker(
    label: String,
    value: Long,
    onChange: (Long) -> Unit,
    labelHidden: Boolean = false,
    swatchWidth: Float? = null,
    swatchHeight: Float? = null,
    swatchCorner: Float? = null,
    modifier: Modifier = Modifier,
) {
    val rgb = value.coerceIn(0L, 0xFFFFFFL).toInt()
    var open by remember { mutableStateOf(false) }
    var r by remember(rgb) { mutableStateOf(((rgb shr 16) and 0xFF).toFloat()) }
    var g by remember(rgb) { mutableStateOf(((rgb shr 8) and 0xFF).toFloat()) }
    var b by remember(rgb) { mutableStateOf((rgb and 0xFF).toFloat()) }
    val swatches = remember { intArrayOf(0xFFFFFF, 0xFFE066, 0xFF6B8B, 0x7ED6DF, 0xA3CB38, 0xD980FA, 0xFFA502, 0x70A1FF) }
    val picked = ((r.toInt().coerceIn(0, 255) shl 16) or (g.toInt().coerceIn(0, 255) shl 8) or b.toInt().coerceIn(0, 255))
    val compact = swatchWidth != null || swatchHeight != null
    val w = (swatchWidth ?: swatchHeight ?: 40f).dp
    val h = (swatchHeight ?: swatchWidth ?: 24f).dp
    val c = (swatchCorner ?: if (compact) 2f else 6f).dp
    Column(modifier = if (compact && labelHidden) modifier else modifier.fillMaxWidth()) {
        Row(
            modifier = (if (compact && labelHidden) Modifier else Modifier.fillMaxWidth().padding(vertical = 8.dp))
                .clickable { open = !open },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!labelHidden) {
                Text(label, modifier = Modifier.weight(1f))
            } else if (!compact) {
                Spacer(Modifier.weight(1f))
            }
            androidx.compose.material3.Surface(
                modifier = Modifier.size(width = w, height = h),
                shape = RoundedCornerShape(c),
                color = Color((0xFF shl 24) or (if (open) picked else rgb)),
                border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
            ) {}
        }
        // Inline expandable picker so it also works inside TYPE_APPLICATION_OVERLAY
        // utility windows where an Activity-scoped AlertDialog token is unavailable.
        androidx.compose.animation.AnimatedVisibility(visible = open) {
            androidx.compose.material3.Surface(
                modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                shape = RoundedCornerShape(12.dp),
                tonalElevation = 2.dp,
                border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        for (swatch in swatches) {
                            androidx.compose.material3.Surface(
                                modifier = Modifier.size(26.dp).clickable {
                                    r = ((swatch shr 16) and 0xFF).toFloat()
                                    g = ((swatch shr 8) and 0xFF).toFloat()
                                    b = (swatch and 0xFF).toFloat()
                                },
                                shape = RoundedCornerShape(13.dp),
                                color = Color((0xFF shl 24) or swatch),
                                border = androidx.compose.foundation.BorderStroke(
                                    if (swatch == picked) 2.dp else 1.dp,
                                    if (swatch == picked) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                                ),
                            ) {}
                        }
                    }
                    Text("R: ${r.toInt()}", style = MaterialTheme.typography.labelMedium)
                    androidx.compose.material3.Slider(value = r, onValueChange = { r = it }, valueRange = 0f..255f)
                    Text("G: ${g.toInt()}", style = MaterialTheme.typography.labelMedium)
                    androidx.compose.material3.Slider(value = g, onValueChange = { g = it }, valueRange = 0f..255f)
                    Text("B: ${b.toInt()}", style = MaterialTheme.typography.labelMedium)
                    androidx.compose.material3.Slider(value = b, onValueChange = { b = it }, valueRange = 0f..255f)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                    ) {
                        androidx.compose.material3.TextButton(onClick = {
                            r = ((rgb shr 16) and 0xFF).toFloat()
                            g = ((rgb shr 8) and 0xFF).toFloat()
                            b = (rgb and 0xFF).toFloat()
                            open = false
                        }) { Text(BernText.string("bern.close.cancel")) }
                        androidx.compose.material3.TextButton(onClick = {
                            onChange(picked.toLong())
                            open = false
                        }) { Text(BernText.string("bern.window.done")) }
                    }
                }
            }
        }
    }
}

// @bern:wear-skip-end

// @bern:wear-skip-start
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun <T> BernPicker(
    label: String,
    options: List<T>,
    selected: T,
    optionLabel: (T) -> String,
    onSelect: (T) -> Unit,
    style: String,
    modifier: Modifier = Modifier,
    labelHidden: Boolean = false,
    shape: BernShape? = null,
    /// An item of a `Flow`: at its own width, and chips without a label of
    /// their own are items of the flow.
    inFlow: Boolean = false,
    /// In a row beside other views: at its own width, a menu as the chosen
    /// option in words that open the others, as a setting's value at the
    /// end of its row.
    inRow: Boolean = false,
    prompt: String = "",
) {
    val menu = style != "segmented" && style != "radio" && style != "inline" && style != "chips" && style != "combobox"
    if (inRow && shape == null && menu) {
        var expanded by remember { mutableStateOf(false) }
        Box(modifier) {
            // In the words' colors, not the accent: a choice, not an action.
            TextButton(
                onClick = { expanded = true },
                contentPadding = PaddingValues(start = 12.dp, end = 4.dp),
                colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurfaceVariant),
                modifier = Modifier.semantics { contentDescription = label },
            ) {
                Text(optionLabel(selected), maxLines = 1)
                Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
            }
            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                for (option in options) {
                    DropdownMenuItem(
                        text = { Text(optionLabel(option)) },
                        leadingIcon = if (option == selected) {
                            { Icon(Icons.Filled.Check, contentDescription = null) }
                        } else {
                            null
                        },
                        onClick = {
                            onSelect(option)
                            expanded = false
                        },
                    )
                }
            }
        }
        return
    }
    // A capsule of its own height: the chosen option on a tonal button,
    // opening a menu of the others.
    if (shape != null && menu) {
        var expanded by remember { mutableStateOf(false) }
        Box(modifier) {
            FilledTonalButton(
                onClick = { expanded = true },
                shape = CircleShape,
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                    contentColor = MaterialTheme.colorScheme.onSurface,
                ),
                modifier = (if (shape.height != null) Modifier.height(shape.height) else Modifier)
                    .semantics { contentDescription = label },
            ) {
                Text(optionLabel(selected), maxLines = 1)
                Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
            }
            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                for (option in options) {
                    DropdownMenuItem(
                        text = { Text(optionLabel(option)) },
                        leadingIcon = if (option == selected) {
                            { Icon(Icons.Filled.Check, contentDescription = null) }
                        } else {
                            null
                        },
                        onClick = {
                            onSelect(option)
                            expanded = false
                        },
                    )
                }
            }
        }
        return
    }
    when (style) {
        "segmented" -> Column(modifier.semantics { if (labelHidden) contentDescription = label }) {
            if (!labelHidden) Text(label, style = MaterialTheme.typography.bodyMedium)
            val baseShape = if (shape?.capsule == true) CircleShape else SegmentedButtonDefaults.baseShape
            val segMod = shape?.height?.let { Modifier.height(it) } ?: Modifier
            SingleChoiceSegmentedButtonRow(if (inFlow || inRow) Modifier else Modifier.fillMaxWidth()) {
                options.forEachIndexed { index, option ->
                    SegmentedButton(
                        selected = option == selected,
                        onClick = { onSelect(option) },
                        shape = SegmentedButtonDefaults.itemShape(index, options.size, baseShape = baseShape),
                        modifier = segMod,
                        // The design's segments (`.c-seg`) mark the chosen one
                        // by its fill alone, without a check mark.
                        icon = {},
                    ) {
                        // The row sizes its segments by their least widths; a
                        // label's is its longest word, so "已安装 3" would lose
                        // its count. Here it is the whole label.
                        Text(optionLabel(option), Modifier.width(IntrinsicSize.Max), maxLines = 1)
                    }
                }
            }
        }
        // A Material filter chip per option. In a flow the chips are items
        // of the flow; elsewhere they wrap in a flow of their own.
        "chips" -> {
            val flat = inFlow && labelHidden
            val chipShape = if (shape?.capsule == true) CircleShape else FilterChipDefaults.shape
            val chips = @Composable {
                options.forEachIndexed { index, option ->
                    FilterChip(
                        selected = option == selected,
                        onClick = { onSelect(option) },
                        label = { Text(optionLabel(option), maxLines = 1) },
                        shape = chipShape,
                        modifier = if (flat && index == 0) modifier else Modifier,
                    )
                }
            }
            if (flat) {
                chips()
            } else {
                Column(modifier.semantics { if (labelHidden) contentDescription = label }) {
                    if (!labelHidden) Text(label, style = MaterialTheme.typography.bodyMedium)
                    BernFlow(8.dp) { chips() }
                }
            }
        }
        "radio", "inline" -> Column(modifier.semantics { if (labelHidden) contentDescription = label }) {
            if (!labelHidden) Text(label, style = MaterialTheme.typography.bodyMedium)
            for (option in options) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .selectable(selected = option == selected, role = Role.RadioButton, onClick = { onSelect(option) })
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = option == selected, onClick = null)
                    Spacer(Modifier.width(12.dp))
                    Text(optionLabel(option))
                }
            }
        }
        "combobox" -> {
            var expanded by remember { mutableStateOf(false) }
            val selectedLabel = optionLabel(selected)
            var query by remember(selectedLabel) { mutableStateOf(selectedLabel) }
            val filtered = remember(options, query, expanded) {
                val trimmed = query.trim()
                if (!expanded || trimmed.isEmpty() || trimmed == selectedLabel) options
                else options.filter { optionLabel(it).contains(trimmed, ignoreCase = true) }
            }
            ExposedDropdownMenuBox(
                expanded = expanded,
                onExpandedChange = { next ->
                    expanded = next
                    if (next) query = ""
                    else query = selectedLabel
                },
                modifier = modifier,
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = {
                        query = it
                        expanded = true
                    },
                    singleLine = true,
                    label = if (labelHidden) null else { { Text(label) } },
                    placeholder = if (prompt.isNotEmpty()) { { Text(prompt) } } else null,
                    trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
                    modifier = Modifier
                        .menuAnchor(MenuAnchorType.PrimaryEditable)
                        .then(if (inFlow || inRow) Modifier.widthIn(min = 160.dp) else Modifier.fillMaxWidth()),
                )
                ExposedDropdownMenu(
                    expanded = expanded,
                    onDismissRequest = {
                        expanded = false
                        query = selectedLabel
                    },
                ) {
                    for (option in filtered) {
                        val text = optionLabel(option)
                        DropdownMenuItem(
                            text = { Text(text) },
                            leadingIcon = if (option == selected) {
                                { Icon(Icons.Filled.Check, contentDescription = null) }
                            } else null,
                            onClick = {
                                onSelect(option)
                                query = text
                                expanded = false
                            },
                        )
                    }
                }
            }
        }
        else -> {
            var expanded by remember { mutableStateOf(false) }
            ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = it }, modifier = modifier) {
                OutlinedTextField(
                    value = optionLabel(selected).ifEmpty { prompt },
                    onValueChange = {},
                    readOnly = true,
                    label = if (labelHidden) null else { { Text(label) } },
                    trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
                    modifier = Modifier.menuAnchor(MenuAnchorType.PrimaryNotEditable).fillMaxWidth(),
                )
                ExposedDropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                    for (option in options) {
                        DropdownMenuItem(
                            text = { Text(optionLabel(option)) },
                            onClick = {
                                onSelect(option)
                                expanded = false
                            },
                        )
                    }
                }
            }
        }
    }
}

// @bern:wear-skip-end

@Composable
fun BernLanguagePicker(label: String, target: String, labelHidden: Boolean = false, inRow: Boolean = false) {
    BernControl(
        target, "picker", label,
        actions = BernControlActions(select = { BernLanguage.select(it) }, value = { BernLanguage.selection }),
    )
    BernPicker(
        label, listOf("system") + BernLanguage.supported, BernLanguage.selection,
        { if (it == "system") BernText.string("bern.language.system") else BernLanguage.autonym(it) },
        { BernLanguage.select(it) }, "menu", labelHidden = labelHidden, inRow = inRow,
    )
}

// MARK: - Progress and pictures

// @bern:wear-skip-start
/// `Progress(style: ring)`: how far `value` is of `total`, as an arc in the
/// accent from the top, clockwise, with round ends, `width` across and
/// `strokeWidth` thick; at nothing yet, a dot at the top. It lies over what
/// it rings and takes no input.
@Composable
fun BernProgressRing(value: Double, total: Double, width: androidx.compose.ui.unit.Dp, strokeWidth: Double, label: String?) {
    val fraction = if (total > 0) (value / total).coerceIn(0.0, 1.0).toFloat() else 0f
    val shownState = androidx.compose.animation.core.animateFloatAsState(
        fraction, androidx.compose.animation.core.tween(250), label = "ring")
    val accent = MaterialTheme.colorScheme.primary
    androidx.compose.foundation.Canvas(
        Modifier.size(width).semantics {
            progressBarRangeInfo = androidx.compose.ui.semantics.ProgressBarRangeInfo(fraction, 0f..1f)
            if (label != null) contentDescription = label
        }
    ) {
        val stroke = strokeWidth.dp.toPx()
        drawArc(
            accent, -90f, maxOf(shownState.value * 360f, 0.01f), false,
            topLeft = Offset(stroke / 2, stroke / 2),
            size = androidx.compose.ui.geometry.Size(size.width - stroke, size.height - stroke),
            style = androidx.compose.ui.graphics.drawscope.Stroke(stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round),
        )
    }
}

@Composable
fun BernProgress(value: Double?, total: Double, label: String?) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (label != null) Text(label, style = MaterialTheme.typography.bodyMedium)
        if (value == null) {
            CircularProgressIndicator()
        } else {
            val fraction = if (total > 0) (value / total).coerceIn(0.0, 1.0) else 0.0
            LinearProgressIndicator(progress = { fraction.toFloat() }, modifier = Modifier.fillMaxWidth())
        }
    }
}

// @bern:wear-skip-end

/// A picture from a declared resource. With one side given, the other
/// follows the picture's aspect ratio, or `aspect` when given; with neither
/// it takes its container's width. `corner` rounds it; a `template` takes
/// the color of the text around it through its alpha. A label makes it an
/// image for assistive technologies; without one it is decorative. It is
/// read like a picture from the engine, off the main thread; a frame that
/// follows the picture's own proportion reads only its header right away,
/// once, and a picture that cannot be read then takes no room. Where it is
/// dark (`bernDark`) it shows the resource `dark` when given. At `oneSize`,
/// sides that never change, it is double-sampled.
@Composable
fun BernImage(
    name: String,
    label: String?,
    width: Dp?,
    height: Dp?,
    fit: ContentScale,
    corner: Dp? = null,
    template: Boolean = false,
    aspect: Float? = null,
    dark: String? = null,
    oneSize: Boolean = false,
    covers: Boolean = false,
    maxSide: Dp? = null,
    saturation: Float? = null,
    blur: Float = 0f,
    placeholder: (@Composable () -> Unit)? = null,
) {
    val shown = if (dark != null && bernDark()) dark else name
    val url = remember(shown) { BernPictures.resource(shown) }
    val ratio = if (!covers && aspect == null && (width == null || height == null)) {
        BernPictures.ratio(url) ?: return
    } else {
        null
    }
    BernImageURL(url, label, width, height, fit, corner, template, aspect, ratio, twice = oneSize, covers = covers, maxSide = maxSide, saturation = saturation, blur = blur, placeholder = placeholder)
}

/// The frame of a picture: its declared sizes, the other side by `ratio`
/// (a poster's 2:3 until the picture is read), the container's width and
/// `ratio`, or all the room the container gives (`covers`), and its rounded
/// corners.
fun bernPictureFrame(width: Dp?, height: Dp?, ratio: Float?, corner: Dp?, covers: Boolean = false): Modifier {
    val frame = when {
        covers -> Modifier.fillMaxSize()
        width != null && height != null -> Modifier.size(width, height)
        width != null -> Modifier.width(width).height(width / (ratio ?: (2f / 3f)))
        height != null -> Modifier.height(height).width(height * (ratio ?: (2f / 3f)))
        // As wide as the room, or as much as its height leaves.
        ratio != null -> Modifier.aspectRatio(ratio)
        else -> Modifier.fillMaxWidth()
    }
    return if (corner != null) frame.clip(RoundedCornerShape(corner)) else frame
}

// MARK: - Groups and layout

/// Equal columns no narrower than `minWidth`, as many as fit, `gap`
/// apart and rows `rowGap` apart (`gap` unless given); children fill them
/// row by row. With `cellRatio` every row is the column width ÷ `cellRatio`
/// \+ `cellExtra` tall, its children at the top; taller content runs into
/// the gap below.
@Composable
fun BernGrid(
    minWidth: Dp,
    gap: Dp,
    rowGap: Dp? = null,
    cellRatio: Float? = null,
    cellExtra: Dp = 0.dp,
    masonry: Boolean = false,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Layout(content, modifier.fillMaxWidth()) { measurables, constraints ->
        val spacing = gap.roundToPx()
        val rowSpacing = rowGap?.roundToPx() ?: spacing
        val width = constraints.maxWidth
        val columns = maxOf(1, (width + spacing) / (minWidth.roundToPx() + spacing))
        val cell = maxOf(0, (width - spacing * (columns - 1)) / columns)
        val placeables = measurables.map {
            it.measure(Constraints(minWidth = cell, maxWidth = cell, minHeight = 0, maxHeight = Constraints.Infinity))
        }
        // Masonry: each item under the column that ends highest so far,
        // the leftmost of those that tie.
        if (masonry) {
            val ends = IntArray(columns)
            val filled = BooleanArray(columns)
            val origins = placeables.map { placeable ->
                val column = ends.indices.minBy { ends[it] }
                val top = if (filled[column]) ends[column] + rowSpacing else 0
                ends[column] = top + placeable.height
                filled[column] = true
                column * (cell + spacing) to top
            }
            return@Layout layout(width, ends.maxOrNull() ?: 0) {
                placeables.forEachIndexed { index, placeable ->
                    placeable.place(origins[index].first, origins[index].second)
                }
            }
        }
        val rows = placeables.chunked(columns)
        val fixed = cellRatio?.takeIf { it > 0f }?.let { (cell / it + cellExtra.toPx()).toInt() }
        val heights = rows.map { row -> fixed ?: row.maxOf { it.height } }
        val total = heights.sum() + rowSpacing * maxOf(0, rows.size - 1)
        layout(width, total) {
            var y = 0
            rows.forEachIndexed { index, row ->
                row.forEachIndexed { column, placeable -> placeable.place(column * (cell + spacing), y) }
                y += heights[index] + rowSpacing
            }
        }
    }
}

/// One layout by the available width and the breakpoints of `[layouts]`.
/// A size without a layout of its own shows the next larger declared one,
/// else the next smaller.
@Composable
fun BernAdaptive(
    target: String?,
    compact: (@Composable () -> Unit)?,
    medium: (@Composable () -> Unit)?,
    expanded: (@Composable () -> Unit)?,
    large: (@Composable () -> Unit)?,
    tv: (@Composable () -> Unit)? = null,
    watch: (@Composable () -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
      CompositionLocalProvider(LocalBernFlex provides null) {
        // A watch or television shows its own layout where there is one;
        // elsewhere the width chooses.
        val size = if (BernHost.watch && watch != null) "watch"
        else if (BernHost.television && tv != null) "tv"
        else BernHost.layouts.sizeOf(maxWidth.value.toDouble())
        if (target != null) BernControl(target, "adaptive", "", actions = BernControlActions(value = { size }))
        if (size == "watch") {
            key("watch") { watch?.invoke() }
        } else if (size == "tv") {
            key("tv") { tv?.invoke() }
        } else {
            val layouts = listOf("compact" to compact, "medium" to medium, "expanded" to expanded, "large" to large)
            val at = layouts.indexOfFirst { it.first == size }
            val shown = (layouts.drop(at) + layouts.take(at).reversed()).firstOrNull { it.second != null }
            if (shown != null) key(shown.first) { shown.second?.invoke() }
        }
      }
    }
}

// MARK: - Menus

// @bern:wear-skip-start
internal class BernPopupPositionProvider(
    private val placement: String?,
    private val gapPx: Int,
    private val centered: Boolean = false,
) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val rawX = if (centered) {
            anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
        } else if (layoutDirection == LayoutDirection.Rtl) {
            anchorBounds.right - popupContentSize.width
        } else {
            anchorBounds.left
        }
        val x = rawX.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0))
        val aboveY = anchorBounds.top - popupContentSize.height - gapPx
        val belowY = anchorBounds.bottom + gapPx
        val rawY = when (placement) {
            "above" -> if (aboveY >= 0) aboveY else belowY
            "below" -> if (belowY + popupContentSize.height <= windowSize.height) belowY else aboveY
            else -> if (belowY + popupContentSize.height <= windowSize.height) belowY else aboveY
        }
        val y = rawY.coerceIn(0, (windowSize.height - popupContentSize.height).coerceAtLeast(0))
        return IntOffset(x, y)
    }
}

/// A button opening a menu of commands. With an icon only the icon shows
/// (`iconOnly`, or an icon in a top bar); with a `shape` height it is a
/// round tonal button of that diameter, or a tonal capsule with its label.
@Composable
fun BernMenu(
    label: String,
    icon: ImageVector?,
    modifier: Modifier = Modifier,
    iconOnly: Boolean = false,
    shape: BernShape? = null,
    bold: Boolean = false,
    placement: String? = null,
    items: @Composable (dismiss: () -> Unit) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) expanded = false }
    val showing = expanded && pageVisible
    val weight = if (bold) FontWeight.Bold else null
    val density = LocalDensity.current
    Box(modifier) {
        val height = shape?.height
        if (icon != null && (iconOnly || shape == null)) {
            if (height != null) {
                FilledTonalIconButton(onClick = { expanded = true }, modifier = Modifier.size(height)) {
                    Icon(icon, contentDescription = label)
                }
            } else {
                IconButton(onClick = { expanded = true }) { Icon(icon, contentDescription = label) }
            }
        } else if (shape != null) {
            FilledTonalButton(
                onClick = { expanded = true },
                shape = CircleShape,
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                modifier = if (height != null) Modifier.height(height) else Modifier,
            ) {
                if (icon != null) {
                    Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                }
                Text(label, fontWeight = weight, maxLines = 1)
            }
        } else if (iconOnly) {
            TextButton(onClick = { expanded = true }) {
                Text(label, fontWeight = weight, maxLines = 1)
            }
        } else {
            TextButton(onClick = { expanded = true }) {
                Text(label, fontWeight = weight)
                Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
            }
        }
        if (placement != null) {
            if (showing) {
                val gapPx = with(density) { 4.dp.roundToPx() }
                Popup(
                    popupPositionProvider = BernPopupPositionProvider(placement, gapPx),
                    onDismissRequest = { expanded = false },
                    properties = PopupProperties(focusable = true),
                ) {
                    Surface(
                        shape = MenuDefaults.shape,
                        color = MenuDefaults.containerColor,
                        tonalElevation = MenuDefaults.TonalElevation,
                        shadowElevation = MenuDefaults.ShadowElevation,
                    ) {
                        BernPopupContent {
                            Column(Modifier.padding(vertical = 8.dp).width(IntrinsicSize.Max)) {
                                items { expanded = false }
                            }
                        }
                    }
                }
            }
        } else {
            DropdownMenu(expanded = showing, onDismissRequest = { expanded = false }) {
                BernPopupContent { Column { items { expanded = false } } }
            }
        }
    }
}

@Composable
fun BernMenuItem(
    label: String,
    icon: ImageVector?,
    enabled: Boolean,
    destructive: Boolean,
    checked: Boolean? = null,
    onClick: () -> Unit,
) {
    val leading: (@Composable () -> Unit)? = when {
        icon != null -> { { Icon(icon, contentDescription = null) } }
        checked == true -> { { Icon(BernIcons.get("checkmark"), contentDescription = null) } }
        checked == false -> { { Spacer(Modifier.size(24.dp)) } }
        else -> null
    }
    val trailing: (@Composable () -> Unit)? = if (icon != null && checked != null) {
        if (checked) { { Icon(BernIcons.get("checkmark"), contentDescription = null) } }
        else { { Spacer(Modifier.size(24.dp)) } }
    } else {
        null
    }
    DropdownMenuItem(
        text = {
            Text(label, color = if (destructive) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface)
        },
        leadingIcon = leading,
        trailingIcon = trailing,
        enabled = enabled,
        onClick = onClick,
    )
}

/// A button with a `ContextMenu`: a long press, or a secondary click with a
/// mouse, opens the menu at the button. The press that opens it does not
/// also press the button.
@Composable
fun BernContextMenu(menu: @Composable (dismiss: () -> Unit) -> Unit, content: @Composable () -> Unit) {
    var open by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) open = false }
    Box(Modifier.bernMenuPress { open = true }) {
        content()
        DropdownMenu(expanded = open && pageVisible, onDismissRequest = { open = false }) {
            BernPopupContent { Column { menu { open = false } } }
        }
    }
}

/// The pointer events of an element that is not a button: a double tap or
/// click, the `ContextMenu` a long press or a secondary click opens at the
/// element, and the notches of a wheel. Single taps still reach the element.
@Composable
fun BernPointerEvents(
    modifier: Modifier = Modifier,
    onDoubleTap: (() -> Unit)? = null,
    onWheelUp: (() -> Unit)? = null,
    onWheelDown: (() -> Unit)? = null,
    onHover: (() -> Unit)? = null,
    hoverDelay: Double = 0.0,
    onHoveredChange: ((Boolean) -> Unit)? = null,
    menu: (@Composable (dismiss: () -> Unit) -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val pageVisible = LocalBernPageVisible.current
    LaunchedEffect(pageVisible) { if (!pageVisible) open = false }
    val openMenu = { open = true }
    BernPointerBox(modifier, onDoubleTap, if (menu != null) openMenu else null, onWheelUp, onWheelDown, onHover, hoverDelay, onHoveredChange) {
        content()
        if (menu != null) DropdownMenu(expanded = open && pageVisible, onDismissRequest = { open = false }) {
            BernPopupContent { Column { menu { open = false } } }
        }
    }
}

// @bern:wear-skip-end

/// Bounded LRU keep-alive host for top-level navigation pages (`Tabs` and
/// `SplitView` detail `Match`). Keeps up to `maxRetained` recently visited
/// pages warm in `SaveableStateHolder` while isolating hidden pages from
/// focus, input, semantics, chrome, shortcuts, timers, popups, media surfaces
/// and offscreen lazy-grid slots.
@Composable
fun <K> BernKeepAlivePages(
    activeKey: K,
    visibleKeys: List<K>? = null,
    maxRetained: Int = if (BernHost.lowRam || BernHost.watch) 2 else 3,
    content: @Composable (K) -> Unit,
) {
    val limit = maxRetained.coerceAtLeast(1)
    val saveableHolder = rememberSaveableStateHolder()
    // Insertion-ordered map preserves slot-table ordering across hot switches
    // while tracking last-used order via a monotonic counter for LRU eviction.
    val pages = remember { LinkedHashMap<K, Long>() }
    val clock = remember { longArrayOf(0L) }
    val evicted = ArrayList<Any>()
    if (visibleKeys != null) {
        val allowed = visibleKeys.toHashSet()
        val iter = pages.entries.iterator()
        while (iter.hasNext()) {
            val entry = iter.next()
            if (entry.key != activeKey && entry.key !in allowed) {
                evicted.add(BernKey.of(entry.key))
                iter.remove()
            }
        }
    }
    clock[0] += 1L
    pages[activeKey] = clock[0]
    while (pages.size > limit) {
        var oldestKey: K? = null
        var oldestTick = Long.MAX_VALUE
        var found = false
        for ((k, tick) in pages) {
            if (k != activeKey && tick < oldestTick) {
                oldestTick = tick
                oldestKey = k
                found = true
            }
        }
        if (!found) break
        @Suppress("UNCHECKED_CAST")
        val dropKey = oldestKey as K
        pages.remove(dropKey)
        evicted.add(BernKey.of(dropKey))
    }
    if (evicted.isNotEmpty()) {
        SideEffect {
            for (slotKey in evicted) saveableHolder.removeState(slotKey)
        }
    }
    val snapshot = pages.keys.toList()
    Box(Modifier.fillMaxSize()) {
        for (pageKey in snapshot) {
            val slotKey = BernKey.of(pageKey)
            key(slotKey) {
                val visible = pageKey == activeKey
                BernKeepAlivePageSlot(visible = visible) {
                    saveableHolder.SaveableStateProvider(slotKey) {
                        content(pageKey)
                    }
                }
            }
        }
    }
}

@Composable
private fun BernKeepAlivePageSlot(
    visible: Boolean,
    content: @Composable () -> Unit,
) {
    val focusManager = LocalFocusManager.current
    var wasVisible by remember { mutableStateOf(visible) }
    var settledHidden by remember { mutableStateOf(false) }
    LaunchedEffect(visible) {
        if (visible) {
            wasVisible = true
            settledHidden = false
        } else {
            if (wasVisible) {
                wasVisible = false
                focusManager.clearFocus(force = true)
            }
            // Allow one measure frame so virtualized grids/rows observe
            // LocalBernPageVisible == false and drop offscreen slots, then
            // park the hidden page with zero layout or draw work.
            withFrameNanos { }
            settledHidden = true
        }
    }
    val slotModifier = if (visible) {
        Modifier.fillMaxSize()
    } else {
        Modifier
            .fillMaxSize()
            .focusProperties { canFocus = false }
            .clearAndSetSemantics {}
    }
    CompositionLocalProvider(LocalBernPageVisible provides visible) {
        Layout(
            content = content,
            modifier = slotModifier,
        ) { measurables, constraints ->
            val loose = constraints.copy(minWidth = 0, minHeight = 0)
            if (visible) {
                val placeables = measurables.map { it.measure(loose) }
                val width = constraints.constrainWidth(placeables.maxOfOrNull { it.width } ?: 0)
                val height = constraints.constrainHeight(placeables.maxOfOrNull { it.height } ?: 0)
                layout(width, height) {
                    placeables.forEach { it.placeRelative(0, 0) }
                }
            } else if (!settledHidden) {
                measurables.forEach { it.measure(loose) }
                layout(0, 0) {}
            } else {
                layout(0, 0) {}
            }
        }
    }
}

/// Runs `open` on a secondary click, or once a press has been held without
/// moving; it sees the press before the views inside, and takes the rest of
/// it from them.
fun Modifier.bernMenuPress(open: () -> Unit): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        if (currentEvent.buttons.isSecondaryPressed) {
            currentEvent.changes.forEach { it.consume() }
            open()
            return@awaitEachGesture
        }
        val released = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
            while (true) {
                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                if (!change.pressed || (change.position - down.position).getDistance() > viewConfiguration.touchSlop) break
            }
        }
        if (released == null) {
            open()
            do {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                event.changes.forEach { it.consume() }
            } while (event.changes.any { it.pressed })
        }
    }
}

// @bern:wear-skip-start
// MARK: - Navigation

/// A row that pushes a route. In a section's rows it is as tall as they
/// make it; elsewhere it keeps a list item's room above and below.
@Composable
fun BernNavLink(onClick: () -> Unit, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val inRows = LocalBernInRows.current
    Row(
        modifier
            .fillMaxWidth()
            .bernTelevisionFocus(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = if (inRows) 0.dp else 16.dp, vertical = if (inRows) 0.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), content = content)
        Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
    }
}

/// A sidebar beside the selected destination where the window is wide; a
/// list of destinations that opens one where it is narrow, with the
/// system back returning to the list.
@Composable
fun BernSplitView(
    title: String,
    showingDetail: MutableState<Boolean>,
    sidebarWidth: Dp = 280.dp,
    sidebarStyle: BernStyle? = null,
    detailStyle: BernStyle? = null,
    collapsed: Boolean = false,
    onCollapsed: ((Boolean) -> Unit)? = null,
    header: (@Composable () -> Unit)? = null,
    sidebar: @Composable (showDetail: () -> Unit) -> Unit,
    footer: (@Composable ColumnScope.() -> Unit)? = null,
    detail: @Composable () -> Unit,
    detailFooter: (@Composable ColumnScope.() -> Unit)? = null,
) {
    var showingDetail by showingDetail
    val rail = LocalBernWindow.current.rail
    val palette = bernPalette()
    val sidebarBg = sidebarStyle?.base?.background?.let { Modifier.background(palette.color(it)) } ?: Modifier
    val detailBg = detailStyle?.base?.background?.let { Modifier.background(palette.color(it)) } ?: Modifier
    val side = if (rail) 8.dp else 16.dp
    // The sidebar's own top and bottom areas, such as the application's
    // name and the account, stay put while the destinations scroll.
    val list: @Composable (() -> Unit) -> Unit = { showDetail ->
        CompositionLocalProvider(LocalBernRail provides rail) {
            Column(
                Modifier.fillMaxHeight(),
                horizontalAlignment = if (rail) Alignment.CenterHorizontally else Alignment.Start,
            ) {
                if (header != null) {
                    Column(
                        Modifier.fillMaxWidth().padding(horizontal = side, vertical = 12.dp),
                        horizontalAlignment = if (rail) Alignment.CenterHorizontally else Alignment.Start,
                    ) { header() }
                }
                Column(
                    Modifier.weight(1f).verticalScroll(rememberScrollState())
                        .padding(horizontal = if (rail) 0.dp else 12.dp),
                ) {
                    sidebar(showDetail)
                }
                if (footer != null) {
                    if (!rail) HorizontalDivider()
                    Column(
                        Modifier.fillMaxWidth().padding(horizontal = side, vertical = 8.dp),
                        horizontalAlignment = if (rail) Alignment.CenterHorizontally else Alignment.Start,
                    ) { footer() }
                }
            }
        }
    }
    val detailPane: @Composable () -> Unit = if (detailFooter != null) {
        {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).fillMaxWidth()) { detail() }
                Column(Modifier.fillMaxWidth()) { detailFooter() }
            }
        }
    } else {
        detail
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        if (maxWidth >= 600.dp) {
            val toggle: (@Composable RowScope.() -> Unit)? = onCollapsed?.let { change ->
                {
                    IconButton(onClick = { change(!collapsed) }) {
                        Icon(BernIcons.get("sidebar.left"), contentDescription = null)
                    }
                }
            }
            // A detail without a title leaves the bar out, and its room.
            BernChrome(title = title.ifEmpty { null }, leading = toggle)
            Row(Modifier.fillMaxSize()) {
                if (!collapsed) {
                    Box(Modifier.width(if (rail) 96.dp else sidebarWidth).fillMaxHeight().then(sidebarBg)) { list {} }
                    VerticalDivider()
                }
                Box(Modifier.weight(1f).fillMaxHeight().then(detailBg)) { detailPane() }
            }
        } else if (showingDetail) {
            BernChrome(title = title, back = { showingDetail = false })
            Box(Modifier.fillMaxSize().then(detailBg)) { detailPane() }
        } else {
            Box(Modifier.fillMaxSize().then(sidebarBg)) { list { showingDetail = true } }
        }
    }
}

@Composable
fun BernSidebarSection(title: String?, content: @Composable () -> Unit) {
    if (title != null) {
        Text(
            title,
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 16.dp, top = 16.dp, bottom = 8.dp),
        )
    }
    content()
}

/// Whether the sidebar is drawn as a navigation rail: `window.rail`.
val LocalBernRail = androidx.compose.runtime.compositionLocalOf { false }

@Composable
fun BernSidebarItem(label: String, icon: ImageVector?, selected: Boolean, badge: Long? = null, onClick: () -> Unit) {
    if (LocalBernRail.current) {
        NavigationRailItem(
            selected = selected,
            onClick = onClick,
            icon = { icon?.let { Icon(it, contentDescription = null) } },
            label = { Text(label, maxLines = 1) },
        )
        return
    }
    NavigationDrawerItem(
        label = { Text(label, fontWeight = if (selected) androidx.compose.ui.text.font.FontWeight.Bold else null) },
        icon = icon?.let { { Icon(it, contentDescription = null) } },
        // A live count beside the page, hidden at zero.
        badge = if (badge != null && badge > 0) {
            { Text("$badge") }
        } else {
            null
        },
        selected = selected,
        onClick = onClick,
    )
}

/// Whether the tab bar floats as a capsule (`Tabs(bar: floating)`).
val LocalBernFloatingTabs = androidx.compose.runtime.compositionLocalOf { false }

/// Where floating tabs and their accessory begin, from the top of the
/// window, in pixels: what scrolls under them needs that much more room
/// at its end.
val LocalBernBarTop = androidx.compose.runtime.compositionLocalOf<androidx.compose.runtime.State<Float>?> { null }

/// The tabs of a television's rail, and whether it is open; `null` off one.
val LocalBernTabRail = androidx.compose.runtime.compositionLocalOf<Boolean?> { null }

/// A rail stands its tabs in a column: what they ask of a row means nothing
/// there.
private object BernRailScope : RowScope {
    override fun Modifier.weight(weight: Float, fill: Boolean): Modifier = this
    override fun Modifier.align(alignment: Alignment.Vertical): Modifier = this
    override fun Modifier.alignBy(alignmentLine: androidx.compose.ui.layout.HorizontalAlignmentLine): Modifier = this
    override fun Modifier.alignByBaseline(): Modifier = this
    override fun Modifier.alignBy(alignmentLineBlock: (androidx.compose.ui.layout.Measured) -> Int): Modifier = this
}

/// The tabs as Android TV has them: a collapsed icon rail beside the
/// pages that opens as a modal drawer over the content while the remote
/// stands in it, so opening the drawer never reflows the page. Focus
/// highlights destinations; pressing select switches the page.
@Composable
private fun BernTabRail(
    content: @Composable () -> Unit,
    accessory: (@Composable () -> Unit)?,
    bar: @Composable RowScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val barTop = remember { mutableFloatStateOf(Float.POSITIVE_INFINITY) }
    val target = if (open) 216.dp else 80.dp
    val reduce = bernReduceMotion()
    val widthState = if (reduce) {
        rememberUpdatedState(target)
    } else {
        androidx.compose.animation.core.animateDpAsState(target, label = "rail")
    }
    CompositionLocalProvider(LocalBernBarTop provides barTop) {
        Box(Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize().padding(start = 80.dp)) {
                Box(Modifier.fillMaxSize()) { content() }
                if (accessory != null) {
                    Box(
                        Modifier
                            .align(Alignment.BottomCenter)
                            .padding(start = 24.dp, end = 24.dp, bottom = 14.dp)
                            .widthIn(max = 560.dp)
                            .fillMaxWidth()
                            .onGloballyPositioned { barTop.floatValue = it.boundsInRoot().top },
                    ) { accessory() }
                }
            }
            if (open) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .zIndex(1f)
                        .background(Color.Black.copy(alpha = 0.42f)),
                )
            }
            Surface(
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .zIndex(2f)
                    .layout { measurable, constraints ->
                        val w = widthState.value.roundToPx().coerceIn(constraints.minWidth, constraints.maxWidth)
                        val placeable = measurable.measure(constraints.copy(minWidth = w, maxWidth = w))
                        layout(w, placeable.height) { placeable.placeRelative(0, 0) }
                    }
                    .fillMaxHeight()
                    .onFocusChanged { open = it.hasFocus },
                shape = RoundedCornerShape(topEnd = if (open) 20.dp else 0.dp, bottomEnd = if (open) 20.dp else 0.dp),
                color = if (open) MaterialTheme.colorScheme.surfaceContainer.copy(alpha = 0.96f) else Color.Transparent,
                shadowElevation = if (open) 12.dp else 0.dp,
            ) {
                Column(
                    Modifier.fillMaxSize().padding(horizontal = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterVertically),
                ) {
                    CompositionLocalProvider(LocalBernTabRail provides open) { BernRailScope.bar() }
                }
            }
        }
    }
}

/// The floating tabs of a phone on its side, which has width to spare and
/// no height: a rail of icons beside the pages, the accessory a capsule
/// over their foot.
@Composable
private fun BernSideTabs(content: @Composable () -> Unit, accessory: (@Composable () -> Unit)?, bar: @Composable RowScope.() -> Unit) {
    val barTop = remember { mutableFloatStateOf(Float.POSITIVE_INFINITY) }
    // As under the floating bars: the pages reach the screen's bottom edge.
    val below = LocalBernBarsPadding.current.calculateBottomPadding()
    CompositionLocalProvider(LocalBernFloatingTabs provides true, LocalBernBarTop provides barTop) {
        Row(
            Modifier.fillMaxSize().layout { measurable, constraints ->
                val extra = below.roundToPx()
                val tall = if (constraints.hasBoundedHeight) constraints.maxHeight + extra else constraints.maxHeight
                val placeable = measurable.measure(constraints.copy(minHeight = tall, maxHeight = tall))
                layout(placeable.width, constraints.maxHeight) { placeable.place(0, 0) }
            },
        ) {
            Column(
                Modifier.width(72.dp).fillMaxHeight().padding(horizontal = 8.dp).padding(bottom = below),
                verticalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterVertically),
            ) {
                CompositionLocalProvider(LocalBernTabRail provides false) { BernRailScope.bar() }
            }
            Box(Modifier.weight(1f).fillMaxHeight()) {
                Box(Modifier.fillMaxSize()) { content() }
                if (accessory != null) {
                    Box(
                        Modifier
                            .align(Alignment.BottomCenter)
                            .padding(bottom = below)
                            .widthIn(max = 520.dp)
                            .fillMaxWidth()
                            .onGloballyPositioned { barTop.floatValue = it.boundsInRoot().top },
                    ) { accessory() }
                }
            }
        }
    }
}

/// Tab pages above a navigation bar; `floating`, the bar a capsule clear
/// of the screen's edges, the accessory a capsule above it, as on iOS, and
/// a rail beside them on a phone on its side. On a television, a rail
/// beside them.
@Composable
fun BernTabs(
    floating: Boolean = false,
    content: @Composable () -> Unit,
    accessory: (@Composable () -> Unit)? = null,
    bar: @Composable RowScope.() -> Unit,
) {
    if (BernHost.television) {
        BernTabRail(content, accessory, bar)
    } else if (floating && LocalBernWindow.current.short) {
        BernSideTabs(content, accessory, bar)
    } else if (floating) {
        // The pages run under the floating bars to the screen's bottom, as
        // under iOS's; a scroll view they cover ends with room for them.
        val barTop = remember { mutableFloatStateOf(Float.POSITIVE_INFINITY) }
        // The window keeps its content above the system's navigation bar;
        // here the pages reach under it, to the screen's bottom edge, and
        // the bars stand above it.
        val below = LocalBernBarsPadding.current.calculateBottomPadding()
        CompositionLocalProvider(LocalBernFloatingTabs provides true, LocalBernBarTop provides barTop) {
            Box(
                Modifier.fillMaxSize().layout { measurable, constraints ->
                    val extra = below.roundToPx()
                    val tall = if (constraints.hasBoundedHeight) constraints.maxHeight + extra else constraints.maxHeight
                    val placeable = measurable.measure(constraints.copy(minHeight = tall, maxHeight = tall))
                    layout(placeable.width, constraints.maxHeight) { placeable.place(0, 0) }
                },
            ) {
                Box(Modifier.fillMaxSize()) { content() }
                Column(
                    Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .onGloballyPositioned { barTop.floatValue = it.boundsInRoot().top },
                ) {
                    accessory?.invoke()
                    Surface(
                        modifier = Modifier
                            .navigationBarsPadding()
                            .padding(bottom = below)
                            .padding(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 10.dp)
                            .fillMaxWidth()
                            .height(64.dp),
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.surfaceContainer,
                        tonalElevation = 3.dp,
                        shadowElevation = 6.dp,
                    ) {
                        Row(Modifier.fillMaxSize().padding(4.dp), verticalAlignment = Alignment.CenterVertically, content = bar)
                    }
                }
            }
        }
    } else {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) { content() }
            accessory?.invoke()
            NavigationBar(content = bar)
        }
    }
}

/// `TabAccessory`: a bar on a raised surface above the navigation bar,
/// as a player shows what is playing over every page; a capsule over a
/// floating bar.
@Composable
fun BernTabAccessory(content: @Composable () -> Unit) {
    if (BernHost.television) {
        Surface(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
            shape = CircleShape,
            color = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.94f),
            tonalElevation = 4.dp,
            shadowElevation = 8.dp,
        ) {
            Box(Modifier.heightIn(min = 56.dp).padding(horizontal = 12.dp, vertical = 4.dp), contentAlignment = Alignment.CenterStart) { content() }
        }
        return
    }
    val floating = LocalBernFloatingTabs.current
    Surface(
        modifier = Modifier.fillMaxWidth().padding(horizontal = if (floating) 20.dp else 12.dp, vertical = 6.dp),
        shape = if (floating) CircleShape else RoundedCornerShape(24.dp),
        color = if (floating) MaterialTheme.colorScheme.surfaceContainer else MaterialTheme.colorScheme.surface,
        tonalElevation = 3.dp,
        shadowElevation = if (floating) 6.dp else 2.dp,
    ) {
        Box(Modifier.heightIn(min = if (floating) 56.dp else 48.dp).padding(horizontal = if (floating) 8.dp else 0.dp), contentAlignment = Alignment.CenterStart) { content() }
    }
}

/// One tab of the navigation bar. `iconOnly` (`Tab(display: icon)`) shows
/// the icon alone, the label its content description. On a floating bar
/// the chosen tab sits on a capsule of its own, in the accent.
@Composable
fun RowScope.BernTabItem(
    label: String,
    icon: ImageVector?,
    selected: Boolean,
    iconOnly: Boolean = false,
    onClick: () -> Unit,
) {
    val rail = LocalBernTabRail.current
    if (rail != null) {
        var focused by remember { mutableStateOf(false) }
        val tint = when {
            focused -> Color.Black
            selected -> MaterialTheme.colorScheme.primary
            else -> MaterialTheme.colorScheme.onSurfaceVariant
        }
        val backing = when {
            focused -> Color.White
            selected -> MaterialTheme.colorScheme.onSurface.copy(alpha = 0.1f)
            else -> Color.Transparent
        }
        Row(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
                .clip(CircleShape)
                .background(backing)
                .onFocusChanged {
                    focused = it.isFocused
                }
                .clickable(role = androidx.compose.ui.semantics.Role.Tab, onClick = onClick)
                .semantics { this.selected = selected; contentDescription = label }
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(icon ?: BernIcons.get(""), contentDescription = null, tint = tint, modifier = Modifier.size(24.dp))
            if (rail) {
                Spacer(Modifier.width(14.dp))
                Text(label, color = tint, style = MaterialTheme.typography.titleSmall, maxLines = 1)
            }
        }
        return
    }
    if (LocalBernFloatingTabs.current) {
        val tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
        val backingState = androidx.compose.animation.animateColorAsState(
            if (selected) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.08f) else Color.Transparent,
            label = "tab",
        )
        Column(
            Modifier
                .weight(1f)
                .fillMaxHeight()
                .clip(CircleShape)
                .drawBehind { drawRect(backingState.value) }
                .clickable(role = androidx.compose.ui.semantics.Role.Tab, onClick = onClick)
                .semantics { this.selected = selected; if (iconOnly) contentDescription = label },
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(icon ?: BernIcons.get(""), contentDescription = null, tint = tint, modifier = Modifier.size(24.dp))
            if (!iconOnly) {
                Text(
                    label,
                    style = MaterialTheme.typography.labelSmall,
                    color = tint,
                    fontWeight = if (selected) androidx.compose.ui.text.font.FontWeight.Bold else null,
                    maxLines = 1,
                )
            }
        }
        return
    }
    NavigationBarItem(
        selected = selected,
        onClick = onClick,
        icon = { Icon(icon ?: BernIcons.get(""), contentDescription = if (iconOnly) label else null) },
        label = if (iconOnly) null else ({ Text(label, fontWeight = if (selected) androidx.compose.ui.text.font.FontWeight.Bold else null) }),
    )
}

// @bern:wear-skip-end

// MARK: - Queries

/// What a query subscription shows, as the session runtime reports it.
sealed class BernQueryPhase<out T> {
    data object Idle : BernQueryPhase<Nothing>()
    data object Loading : BernQueryPhase<Nothing>()
    data class Ready<T>(val data: T) : BernQueryPhase<T>()
    /// New parameters are loading; the previous data stays visible.
    data class Refreshing<T>(val data: T) : BernQueryPhase<T>()
    /// The last request failed; data from the last success stays visible.
    data class Failed<T>(
        val previous: T?, val code: String, val message: String, val hasPrevious: Boolean,
    ) : BernQueryPhase<T>()

    val needsStatusHeader: Boolean
        get() = this is Idle || this is Loading || (this is Failed<*> && !hasPrevious)
}

/// One subscription to a catalog query. Every parameter change is a new
/// request with a new version; the session runtime cancels the previous
/// request and forwards only the answer for the current version, and
/// states older than the last one shown are ignored here as well.
class BernQuery<T>(private val index: Int, private val decode: (BernReader) -> T) {
    var phase by mutableStateOf<BernQueryPhase<T>>(BernQueryPhase.Idle)
        private set
    var count: ((T) -> Int)? = null
    private var version = 0L
    private var subscription: Long? = null
    private var generation = 0L
    private var requested: ByteArray? = null

    /// After each composition: open the subscription for the window and
    /// request the parameters it shows, if they changed.
    fun want(window: BernWindowContext, params: ByteArray) {
        if (window.generation == 0L) return
        try {
            if (subscription != null && generation != window.generation) close()
            if (subscription == null) {
                subscription = BernHost.queryOpen(window, index) { receive(it) }
                generation = window.generation
            }
            if (!params.contentEquals(requested)) request(params)
        } catch (problem: BernCommandFailure) {
            phase = BernQueryPhase.Failed(null, problem.code, problem.message, hasPrevious = false)
        }
    }

    private fun request(params: ByteArray) {
        val subscription = subscription ?: return
        requested = params
        val reader = BernReader(BernNative.queryRequest(BernHost.handle, subscription, params))
        if (reader.u8() != 0) {
            phase = BernQueryPhase.Failed(null, reader.text(), reader.text(), hasPrevious = false)
            return
        }
        receive(reader)
    }

    /// Ask again with the current parameters.
    fun retry() {
        requested?.let(::request)
    }

    fun close() {
        subscription?.let(BernHost::queryClose)
        subscription = null
        requested = null
        version = 0
    }

    private fun receive(bytes: ByteArray) = receive(BernReader(bytes))

    private fun receive(reader: BernReader) {
        try {
            val next = reader.u64()
            if (next < version) return
            val phase: BernQueryPhase<T> = when (reader.u8()) {
                0 -> BernQueryPhase.Idle
                1 -> BernQueryPhase.Loading
                2 -> BernQueryPhase.Ready(decode(reader))
                3 -> BernQueryPhase.Refreshing(decode(reader))
                4 -> {
                    // A previous successful optional can itself be null.
                    val hasPrevious = reader.u8() == 1
                    val previous = if (hasPrevious) decode(reader) else null
                    BernQueryPhase.Failed(previous, reader.text(), reader.text(), hasPrevious)
                }
                else -> throw BernDecodeError("unknown query phase")
            }
            version = next
            this.phase = phase
        } catch (error: Exception) {
            phase = BernQueryPhase.Failed(null, "invalid_state", error.toString(), hasPrevious = false)
        }
    }

    /// Machine-readable state for `ui.inspect`.
    val summary: String
        get() {
            fun size(data: T): String = count?.let { " (${it(data)})" } ?: ""
            return when (val phase = phase) {
                is BernQueryPhase.Idle -> "idle"
                is BernQueryPhase.Loading -> "loading v$version"
                is BernQueryPhase.Ready -> "ready v$version${size(phase.data)}"
                is BernQueryPhase.Refreshing -> "refreshing v$version${size(phase.data)}"
                is BernQueryPhase.Failed ->
                    "failed v$version ${phase.code}: ${phase.message}${phase.previous?.let(::size) ?: ""}"
            }
        }
}

/// Own one subscription in the composition independently of its UI. A hidden
/// presentation emits no layout node or semantics and registers no retry target.
@Composable
fun <T> BernQueryScope(
    query: Int, target: String, params: ByteArray, presented: Boolean,
    decode: (BernReader) -> T, count: ((T) -> Int)?, modifier: Modifier = Modifier,
    content: @Composable (BernQuery<T>) -> Unit,
) {
    val window = LocalBernWindow.current
    val state = remember(query) { BernQuery(query, decode).also { it.count = count } }
    SideEffect { state.want(window, params) }
    DisposableEffect(state) { onDispose { state.close() } }
    if (presented) {
        BernControl(target, "query", "", actions = BernControlActions(activate = { state.retry() }, value = { state.summary }))
        if (modifier == Modifier) content(state) else Box(modifier) { content(state) }
    }
}

/// Only an unanswered query with a header needs its own vertical layout.
@Composable
fun BernQueryStatusLayout(
    active: Boolean, header: @Composable ColumnScope.() -> Unit, content: @Composable () -> Unit,
) {
    if (active) {
        Column {
            header()
            content()
        }
    } else {
        content()
    }
}

/// The existing query phases, rendered only when the owner presents them.
@Composable
fun <T, S> BernQueryView(
    state: BernQuery<T>,
    loading: String,
    empty: String?,
    emptyIcon: String,
    failed: String,
    shown: (T) -> S?,
    skeleton: (@Composable () -> Unit)? = null,
    wrappedSkeleton: Boolean = true,
    skeletonModifier: Modifier = Modifier,
    content: @Composable (S) -> Unit,
) {
    val searchEmpty = LocalBernSearchEmpty.current
    val presented: @Composable (T) -> Unit = { data ->
        val value = shown(data)
        if (value != null) {
            content(value)
        } else if (empty != null) {
            if (searchEmpty != null) {
                // The search's results say it in the middle of their room.
                DisposableEffect(empty) {
                    searchEmpty(empty)
                    onDispose { searchEmpty(null) }
                }
            } else {
                BernUnavailable(empty, BernIcons.get(emptyIcon), null, null)
            }
        }
    }
    val phase = state.phase
    if (skeleton != null && phase !is BernQueryPhase.Failed) {
        val isLoading = phase is BernQueryPhase.Idle || phase is BernQueryPhase.Loading
        BernSkeletonHost(
            active = isLoading,
            loadingLabel = loading,
            wrapped = wrappedSkeleton,
            modifier = skeletonModifier,
            skeleton = skeleton,
        ) {
            when (phase) {
                is BernQueryPhase.Ready -> presented(phase.data)
                is BernQueryPhase.Refreshing -> {
                    BernQueryProgress(loading)
                    presented(phase.data)
                }
                else -> {}
            }
        }
        return
    }
    when (phase) {
        is BernQueryPhase.Idle, is BernQueryPhase.Loading -> BernQueryProgress(loading)
        is BernQueryPhase.Ready -> presented(phase.data)
        is BernQueryPhase.Refreshing -> {
            BernQueryProgress(loading)
            presented(phase.data)
        }
        is BernQueryPhase.Failed -> {
            val previous = phase.previous
            if (previous != null) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Filled.Warning, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Column(Modifier.weight(1f)) {
                        Text(failed)
                        Text(phase.message, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    TextButton(onClick = { state.retry() }) { Text(BernText.string("bern.query.retry")) }
                }
                presented(previous)
            } else {
                BernUnavailable(failed, Icons.Filled.Warning, phase.message) { state.retry() }
            }
        }
    }
}

/// Gentle breathing alpha state for skeleton placeholders, frozen under Reduce
/// Motion or when the enclosing page is hidden. Callers should read `.value` in
/// `drawBehind` / `graphicsLayer` to avoid per-frame recomposition.
@Composable
fun bernSkeletonAlphaState(baseOpacity: Float, pulse: Boolean): State<Float> {
    val clamped = baseOpacity.coerceIn(0f, 1f)
    if (!pulse || bernReduceMotion() || !LocalBernPageVisible.current) {
        return rememberUpdatedState(clamped)
    }
    val transition = rememberInfiniteTransition(label = "bern-skeleton")
    return transition.animateFloat(
        initialValue = clamped,
        targetValue = clamped * 0.55f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 900, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "bern-skeleton-pulse",
    )
}

/// Gentle breathing alpha for skeleton placeholders, frozen under Reduce Motion.
@Composable
fun bernSkeletonAlpha(baseOpacity: Float, pulse: Boolean): Float =
    bernSkeletonAlphaState(baseOpacity, pulse).value

/// Non-interactive theme-aware skeleton placeholder shape.
@Composable
fun BernSkeleton(
    width: Dp? = null,
    height: Dp? = null,
    fraction: Float? = null,
    maxWidth: Dp? = null,
    aspect: Float? = null,
    corner: Dp = 8.dp,
    shape: String = "rect",
    baseOpacity: Float = 0.07f,
    pulse: Boolean = true,
) {
    val clipShape = remember(shape, corner) {
        when (shape) {
            "capsule", "circle" -> CircleShape
            else -> RoundedCornerShape(corner)
        }
    }
    val alphaState = bernSkeletonAlphaState(baseOpacity, pulse)
    val baseColor = LocalContentColor.current
    val sized: Modifier = when {
        width != null && height != null -> Modifier.size(width, height)
        width != null && aspect != null && aspect > 0f -> Modifier.size(width, width / aspect)
        width != null && shape == "circle" -> Modifier.size(width)
        width != null -> Modifier.width(width)
        fraction != null -> {
            val barHeight = height ?: 12.dp
            val clampedFraction = fraction.coerceIn(0.01f, 1f)
            Modifier.layout { measurable, constraints ->
                val maxPx = maxWidth?.roundToPx()
                val fallback = maxPx ?: 200.dp.roundToPx()
                val available = if (constraints.hasBoundedWidth) constraints.maxWidth else fallback
                val bounded = if (maxPx != null) minOf(available, maxPx) else available
                val w = constraints.constrainWidth((bounded * clampedFraction).toInt().coerceAtLeast(0))
                val h = constraints.constrainHeight(barHeight.roundToPx().coerceAtLeast(0))
                val placeable = measurable.measure(Constraints.fixed(w, h))
                layout(w, h) { placeable.placeRelative(0, 0) }
            }
        }
        aspect != null && aspect > 0f -> Modifier.fillMaxWidth().aspectRatio(aspect)
        height != null -> Modifier.fillMaxWidth().height(height)
        else -> Modifier.fillMaxSize()
    }
    Box(
        sized
            .clip(clipShape)
            .drawBehind { drawRect(baseColor.copy(alpha = alphaState.value)) }
            .clearAndSetSemantics {}
    )
}

/// Anti-flicker host switching between projected skeleton placeholders and real
/// content: waits 120 ms before revealing the skeleton so fast loads never flash,
/// and fades the real content in over 150 ms once ready.
@androidx.compose.ui.UiComposable
@Composable
fun BernSkeletonHost(
    active: Boolean,
    loadingLabel: String,
    wrapped: Boolean = true,
    modifier: Modifier = Modifier,
    skeleton: @Composable @androidx.compose.ui.UiComposable () -> Unit,
    content: @Composable @androidx.compose.ui.UiComposable () -> Unit,
) {
    val reduced = bernReduceMotion()
    var showSkeleton by remember { mutableStateOf(false) }
    var hadContent by remember { mutableStateOf(!active) }
    var fadeTarget by remember { mutableFloatStateOf(1f) }
    val contentAlphaState = animateFloatAsState(
        targetValue = if (reduced) 1f else fadeTarget,
        animationSpec = tween(durationMillis = 150),
        label = "bern-skeleton-fade",
    )
    LaunchedEffect(active) {
        if (active) {
            showSkeleton = false
            delay(120)
            if (!reduced) fadeTarget = 0f
            showSkeleton = true
        } else {
            showSkeleton = false
            hadContent = true
            fadeTarget = 1f
        }
    }
    if (active) {
        if (showSkeleton) {
            if (wrapped) {
                Box(
                    modifier.clearAndSetSemantics { contentDescription = loadingLabel },
                    propagateMinConstraints = modifier != Modifier,
                ) {
                    CompositionLocalProvider(LocalBernFlex provides null) { skeleton() }
                }
            } else {
                skeleton()
            }
        } else if (hadContent) {
            if (wrapped) {
                Box(
                    modifier.graphicsLayer { alpha = contentAlphaState.value },
                    propagateMinConstraints = modifier != Modifier,
                ) {
                    CompositionLocalProvider(LocalBernFlex provides null) { content() }
                }
            } else {
                content()
            }
        }
    } else {
        if (wrapped) {
            Box(
                modifier.graphicsLayer { alpha = contentAlphaState.value },
                propagateMinConstraints = modifier != Modifier,
            ) {
                CompositionLocalProvider(LocalBernFlex provides null) { content() }
            }
        } else {
            content()
        }
    }
}

/// A small progress row shown while a query loads or refreshes.
@Composable
fun BernQueryProgress(text: String) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        CircularProgressIndicator(Modifier.size(16.dp), strokeWidth = 2.dp)
        Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/// Nothing to show yet: an icon, a title, why, and a way to try again.
@Composable
fun BernUnavailable(title: String, icon: ImageVector, message: String?, retry: (() -> Unit)?) {
    Column(
        Modifier.fillMaxWidth().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(40.dp))
        Text(title, style = MaterialTheme.typography.titleMedium)
        if (message != null) {
            Text(message, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (retry != null) {
            TextButton(onClick = retry) { Text(BernText.string("bern.query.retry")) }
        }
    }
}

// @bern:wear-skip-start
/// A picker in the top bar: the chosen option, opening a menu of the
/// others, as the bar has room for one line.
@Composable
fun <T> BernToolbarPicker(
    label: String,
    options: List<T>,
    selected: T,
    optionLabel: (T) -> String,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    Box(modifier) {
        TextButton(onClick = { expanded = true }) {
            Text(optionLabel(selected))
            Icon(Icons.Filled.ArrowDropDown, contentDescription = label)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            for (option in options) {
                DropdownMenuItem(
                    text = { Text(optionLabel(option)) },
                    leadingIcon = if (option == selected) {
                        { Icon(Icons.Filled.Check, contentDescription = null) }
                    } else {
                        null
                    },
                    onClick = {
                        onSelect(option)
                        expanded = false
                    },
                )
            }
        }
    }
}

// @bern:wear-skip-end

// MARK: - Inline Markdown

/// A `Text` with `markdown`: its inline Markdown styled, links opening in
/// the browser.
@Composable
fun BernMarkdownText(
    text: String,
    style: TextStyle,
    color: Color,
    lines: Int? = null,
    streaming: Boolean = false,
) {
    val link = MaterialTheme.colorScheme.primary
    val code = bernSurfaceVariant()
    val styled = remember(text, link, code) { bernInlineMarkdown(text, link, code) }
    val shown = rememberBernStreamingText(styled, streaming, bernResolvedTextColor(color, style))
    Text(
        shown,
        style = style,
        color = color,
        maxLines = lines ?: Int.MAX_VALUE,
        overflow = if (lines != null) TextOverflow.Ellipsis else TextOverflow.Clip,
    )
}

/// `**strong**`, `*emphasis*` or `_emphasis_`, `` `code` ``, `~~struck~~`
/// and `[links](address)` as styled text; a backslash takes the next mark
/// literally, and a mark left open styles nothing.
fun bernInlineMarkdown(source: String, link: Color, code: Color): AnnotatedString = buildAnnotatedString {
    val open = ArrayDeque<String>()
    var at = 0
    while (at < source.length) {
        val c = source[at]
        when {
            c == '\\' && at + 1 < source.length -> {
                append(source[at + 1])
                at += 2
            }
            source.startsWith("**", at) || source.startsWith("~~", at) -> {
                val mark = source.substring(at, at + 2)
                if (open.lastOrNull() == mark) {
                    pop()
                    open.removeLast()
                } else {
                    pushStyle(
                        if (mark == "**") SpanStyle(fontWeight = FontWeight.SemiBold)
                        else SpanStyle(textDecoration = TextDecoration.LineThrough)
                    )
                    open.addLast(mark)
                }
                at += 2
            }
            c == '*' || c == '_' -> {
                val mark = c.toString()
                if (open.lastOrNull() == mark) {
                    pop()
                    open.removeLast()
                } else {
                    pushStyle(SpanStyle(fontStyle = FontStyle.Italic))
                    open.addLast(mark)
                }
                at += 1
            }
            c == '`' -> {
                val fence = if (source.startsWith("``", at)) "``" else "`"
                val end = source.indexOf(fence, at + fence.length)
                if (end < 0) {
                    append(c)
                    at += 1
                } else {
                    withStyle(SpanStyle(fontFamily = FontFamily.Monospace, background = code)) {
                        append(source.substring(at + fence.length, end))
                    }
                    at = end + fence.length
                }
            }
            c == '[' -> {
                val middle = source.indexOf("](", at)
                val end = if (middle >= 0) source.indexOf(')', middle + 2) else -1
                if (end < 0) {
                    append(c)
                    at += 1
                } else {
                    val address = source.substring(middle + 2, end)
                    withLink(LinkAnnotation.Url(address, TextLinkStyles(SpanStyle(color = link)))) {
                        append(bernInlineMarkdown(source.substring(at + 1, middle), link, code))
                    }
                    at = end + 1
                }
            }
            else -> {
                append(c)
                at += 1
            }
        }
    }
    while (open.isNotEmpty()) {
        pop()
        open.removeLast()
    }
}

/// Ruby is painted over the original shaped paragraph; its indices and semantics stay intact.
@Composable
fun BernRubyText(
    text: String, style: androidx.compose.ui.text.TextStyle, color: Color, ruby: String,
    lines: Int? = null, lit: (() -> Double)? = null, litPath: (() -> String)? = null,
    litClock: (() -> Double)? = null, litSince: (() -> Double)? = null, mark: BernColor? = null,
    markdown: Boolean = false, streaming: Boolean = false,
) {
    val spans = remember(text, ruby) { bernRuby(text, ruby) }
    if (spans.isEmpty()) {
        if (markdown) BernMarkdownText(text, style, color, lines, streaming)
        else if (mark != null) BernMarkedText(text, style, color, mark, lines, streaming)
        else BernText(text, style, color, lines, lit, litPath, litClock, litSince, streaming)
        return
    }
    val measurer = androidx.compose.ui.text.rememberTextMeasurer()
    val resolved = LocalTextStyle.current.merge(style).let {
        it.copy(color = if (color != Color.Unspecified) color else
            if (it.color != Color.Unspecified) it.color else LocalContentColor.current)
    }
    val base = remember(text) { androidx.compose.ui.text.AnnotatedString(text) }
    val shown = rememberBernStreamingText(base, streaming, resolved.color)
    val small = resolved.copy(fontSize = resolved.fontSize * 0.5f,
        lineHeight = androidx.compose.ui.unit.TextUnit.Unspecified, letterSpacing = 0.sp,
        textAlign = androidx.compose.ui.text.style.TextAlign.Unspecified)
    val path = litPath?.invoke() ?: ""
    val clock = litClock?.invoke() ?: 0.0
    val since = litSince?.invoke() ?: 0.0
    val route = remember(path, clock, since) { BernLitRoute(path, clock, since) }
    val frame = remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    if (route.moving) androidx.compose.runtime.LaunchedEffect(route) {
        var drawn = route.place()
        while (true) androidx.compose.runtime.withFrameNanos {
            val now = route.place()
            if (kotlin.math.abs(now - drawn) >= BERN_LIT_STEP && it - frame.longValue >= 15_000_000L) {
                drawn = now
                frame.longValue = it
            }
        }
    }
    val band = mark?.let { bernPalette().color(it) }
    // Measurement owns these values; clock updates only invalidate drawing.
    val geometry = remember { arrayOfNulls<androidx.compose.ui.text.TextLayoutResult>(1) }
    val readings = remember { ArrayList<BernRubyDrawing>() }
    var reserve = 0f
    androidx.compose.ui.layout.Layout(content = {}, modifier = Modifier
        .semantics { this.text = androidx.compose.ui.text.AnnotatedString(text) }
        .drawBehind {
            val body = geometry[0] ?: return@drawBehind
            frame.longValue
            val value = lit?.invoke() ?: -1.0
            val at = if (value >= 0 && !route.empty) route.place() else value
            val count = text.codePointCount(0, text.length)
            val whole = if (at.isFinite()) at.toInt().coerceIn(0, count) else count
            val edge = text.offsetByCodePoints(0, whole)
            val fraction = if (at.isFinite() && whole < count) (at - whole).toFloat().coerceIn(0f, 1f) else 0f
            for (line in 0 until body.lineCount) {
                val top = body.getLineTop(line)
                val bottom = body.getLineBottom(line)
                translate(top = reserve * (line + 1)) {
                    if (band != null) drawRoundRect(band,
                        androidx.compose.ui.geometry.Offset(body.getLineLeft(line), top + (bottom - top) * 0.74f),
                        androidx.compose.ui.geometry.Size(body.getLineRight(line) - body.getLineLeft(line), (bottom - top) * 0.24f))
                    clipRect(top = top, bottom = bottom) {
                        if (at < 0.0) {
                            drawText(body, alpha = 1f)
                        } else {
                            val start = body.getLineStart(line)
                            val end = body.getLineEnd(line, visibleEnd = true)
                            when {
                                start >= end -> {}
                                edge < start -> drawText(body, alpha = 0.4f)
                                edge >= end -> drawText(body, alpha = 1f)
                                else -> {
                                    drawText(body, alpha = 0.4f)
                                    val safeEdge = edge.coerceIn(start, end - 1)
                                    var pureLtr = body.getParagraphDirection(start) == ResolvedTextDirection.Ltr
                                    if (pureLtr) {
                                        var scan = start
                                        while (scan < end) {
                                            if (body.getBidiRunDirection(scan) != ResolvedTextDirection.Ltr) {
                                                pureLtr = false
                                                break
                                            }
                                            scan += Character.charCount(Character.codePointAt(text, scan))
                                        }
                                    }
                                    if (pureLtr) {
                                        if (safeEdge > start || fraction > 0f) {
                                            val box = body.getBoundingBox(safeEdge)
                                            val right = box.left + box.width * fraction
                                            if (right > 0f) {
                                                clipRect(left = 0f, right = right) { drawText(body) }
                                            }
                                        }
                                    } else {
                                        val litSpans = ArrayList<Pair<Float, Float>>()
                                        var offset = start
                                        while (offset < end && offset <= safeEdge) {
                                            val box = body.getBoundingBox(offset)
                                            val f = if (offset < safeEdge) 1f else fraction
                                            if (f > 0f && box.width > 0f) {
                                                val rtl = body.getBidiRunDirection(offset) == ResolvedTextDirection.Rtl
                                                val l = if (rtl) box.right - box.width * f else box.left
                                                val r = if (rtl) box.right else box.left + box.width * f
                                                if (r > l) litSpans.add(l to r)
                                            }
                                            offset += Character.charCount(Character.codePointAt(text, offset))
                                        }
                                        for ((l, r) in mergeBernLitSpans(litSpans)) {
                                            clipRect(left = l, right = r) { drawText(body) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (reading in readings) {
                val progress = if (at < 0.0) 1f else ((at - reading.scalarStart) / reading.scalarCount).toFloat().coerceIn(0f, 1f)
                translate(reading.x, reading.y) {
                    scale(reading.scale, 1f, androidx.compose.ui.geometry.Offset.Zero) {
                        when {
                            progress <= 0f -> drawText(reading.layout, alpha = 0.4f)
                            progress >= 1f -> drawText(reading.layout, alpha = 1f)
                            else -> {
                                drawText(reading.layout, alpha = 0.4f)
                                clipRect(right = reading.layout.size.width * progress) { drawText(reading.layout) }
                            }
                        }
                    }
                }
            }
        }) { _, constraints ->
        val body = measurer.measure(shown, resolved,
            maxLines = lines ?: Int.MAX_VALUE,
            overflow = if (lines != null) androidx.compose.ui.text.style.TextOverflow.Ellipsis else androidx.compose.ui.text.style.TextOverflow.Clip,
            constraints = androidx.compose.ui.unit.Constraints(minWidth = constraints.minWidth, maxWidth = constraints.maxWidth))
        geometry[0] = body
        reserve = measurer.measure(androidx.compose.ui.text.AnnotatedString("M"), small).size.height.toFloat() + 1.dp.toPx()
        readings.clear()
        for (line in 0 until body.lineCount) {
            val start = body.getLineStart(line)
            val end = body.getLineEnd(line, visibleEnd = true)
            val fragments = spans.mapNotNull { span ->
                val a = maxOf(start, span.start)
                val b = minOf(end, span.end)
                if (a >= b) null else {
                    val reading = bernRubyReading(text, span, a, b)
                    if (reading.isEmpty()) null else {
                        var offset = a
                        var left = Float.POSITIVE_INFINITY
                        var right = Float.NEGATIVE_INFINITY
                        while (offset < b) {
                            val box = body.getBoundingBox(offset)
                            left = minOf(left, box.left); right = maxOf(right, box.right)
                            offset = text.offsetByCodePoints(offset, 1)
                        }
                        Triple(a to b, reading, (left + right) / 2)
                    }
                }
            }.sortedBy { it.third }
            val centers = fragments.map { it.third }
            fragments.forEachIndexed { index, fragment ->
                val annotation = measurer.measure(androidx.compose.ui.text.AnnotatedString(fragment.second), small, softWrap = false)
                val slot = bernRubySlot(centers, index, body.size.width.toFloat())
                val scale = minOf(1f, ((slot.second - slot.first - 1.dp.toPx()).coerceAtLeast(0f)) / annotation.size.width.coerceAtLeast(1))
                val width = annotation.size.width * scale
                val x = (fragment.third - width / 2).coerceIn(slot.first, maxOf(slot.first, slot.second - width))
                readings.add(BernRubyDrawing(annotation, x, body.getLineTop(line) + reserve * line,
                    scale, text.codePointCount(0, fragment.first.first), text.codePointCount(fragment.first.first, fragment.first.second)))
            }
        }
        layout(constraints.constrainWidth(body.size.width),
            constraints.constrainHeight(kotlin.math.ceil(body.size.height + reserve * body.lineCount).toInt())) {}
    }
}

private data class BernRubyDrawing(
    val layout: androidx.compose.ui.text.TextLayoutResult, val x: Float, val y: Float,
    val scale: Float, val scalarStart: Int, val scalarCount: Int,
)

private fun mergeBernLitSpans(spans: MutableList<Pair<Float, Float>>): List<Pair<Float, Float>> {
    if (spans.size <= 1) return spans
    spans.sortBy { it.first }
    val merged = ArrayList<Pair<Float, Float>>(spans.size)
    var curLeft = spans[0].first
    var curRight = spans[0].second
    for (i in 1 until spans.size) {
        val (l, r) = spans[i]
        if (l <= curRight + 0.5f) {
            if (r > curRight) curRight = r
        } else {
            merged.add(curLeft to curRight)
            curLeft = l
            curRight = r
        }
    }
    merged.add(curLeft to curRight)
    return merged
}

data class BernAlertActionSpec(
    val target: String,
    val label: String,
    val role: String,
    val enabled: Boolean,
    val onClick: () -> Unit,
)

val bernTooltipsEnabled = mutableStateOf(true)

fun setBernTooltipsEnabled(enabled: Boolean) {
    bernTooltipsEnabled.value = enabled
}

// @bern:wear-skip-start
@OptIn(ExperimentalMaterial3Api::class)
@Suppress("UNUSED_PARAMETER")
@Composable
fun BernTooltip(
    content: String,
    keys: String? = null,
    placement: String? = null,
    detail: String? = null,
    detailDelay: Double? = null,
    enableLongPress: Boolean = true,
    child: @Composable () -> Unit,
) {
    val enabled = bernTooltipsEnabled.value
    val userInput = enabled && enableLongPress
    val tooltipState = rememberTooltipState()
    LaunchedEffect(userInput) {
        if (!userInput) tooltipState.dismiss()
    }
    val density = LocalDensity.current
    val provider = if (placement != null) {
        val gapPx = with(density) { 4.dp.roundToPx() }
        remember(placement, gapPx) { BernPopupPositionProvider(placement, gapPx, centered = true) }
    } else {
        TooltipDefaults.rememberPlainTooltipPositionProvider()
    }
    val keyText = keys?.let { BernShortcuts.display(it) }.orEmpty()
    val extra = detail?.trim().orEmpty()
    TooltipBox(
        positionProvider = provider,
        tooltip = {
            if (enabled) {
                PlainTooltip {
                    @Composable
                    fun Header() {
                        if (keyText.isEmpty()) {
                            Text(content)
                        } else {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(content)
                                for (cap in keyText.split("+")) {
                                    Surface(
                                        shape = RoundedCornerShape(4.dp),
                                        color = LocalContentColor.current.copy(alpha = 0.14f),
                                        border = BorderStroke(1.dp, LocalContentColor.current.copy(alpha = 0.28f)),
                                    ) {
                                        Text(
                                            cap,
                                            style = MaterialTheme.typography.labelSmall,
                                            modifier = Modifier.padding(horizontal = 4.dp, vertical = 1.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                    if (extra.isEmpty()) {
                        Header()
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Header()
                            Text(
                                extra,
                                style = MaterialTheme.typography.bodySmall,
                                color = LocalContentColor.current.copy(alpha = 0.78f),
                                modifier = Modifier.widthIn(max = 280.dp),
                            )
                        }
                    }
                }
            }
        },
        state = tooltipState,
        enableUserInput = userInput,
    ) {
        child()
    }
}

@Composable
fun BernBanner(
    severity: String,
    title: String?,
    content: String,
    icon: ImageVector?,
    dismissLabel: String?,
    dismissTarget: String?,
    onDismiss: (() -> Unit)?,
    actions: @Composable RowScope.() -> Unit,
) {
    val palette = bernPalette()
    val tint = when (severity) {
        "success" -> palette.color(BernColor.Role("status.success"))
        "warning" -> palette.color(BernColor.Role("status.warning"))
        "error" -> palette.color(BernColor.Role("status.error"))
        else -> MaterialTheme.colorScheme.primary
    }
    if (dismissTarget != null && onDismiss != null) {
        BernControl(
            dismissTarget,
            "button",
            dismissLabel ?: content,
            actions = BernControlActions(activate = onDismiss),
        )
    }
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(10.dp),
        color = tint.copy(alpha = 0.11f),
        border = BorderStroke(1.dp, tint.copy(alpha = 0.28f)),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (icon != null) {
                Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (!title.isNullOrEmpty()) {
                    Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                }
                Text(content, style = MaterialTheme.typography.bodyMedium)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically, content = actions)
            if (onDismiss != null) {
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Filled.Close, contentDescription = dismissLabel ?: "Dismiss")
                }
            }
        }
    }
}

@Composable
fun BernDisclosure(
    target: String,
    label: String,
    icon: ImageVector?,
    externalExpanded: Boolean?,
    onToggle: ((Boolean) -> Unit)?,
    content: @Composable ColumnScope.() -> Unit,
) {
    var localExpanded by remember { mutableStateOf(false) }
    val expanded = externalExpanded ?: localExpanded
    val setExpanded: (Boolean) -> Unit = { next ->
        if (externalExpanded != null) {
            onToggle?.invoke(next)
        } else {
            localExpanded = next
            onToggle?.invoke(next)
        }
    }
    BernControl(
        target,
        "disclosure",
        label,
        actions = BernControlActions(
            activate = { setExpanded(!expanded) },
            setBool = { setExpanded(it) },
            value = { if (expanded) "true" else "false" },
        ),
    )
    Column(Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(role = Role.Button) { setExpanded(!expanded) }
                .padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(
                if (expanded) Icons.Filled.KeyboardArrowDown else Icons.AutoMirrored.Filled.KeyboardArrowRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (icon != null) {
                Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
            }
            Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        }
        AnimatedVisibility(visible = expanded) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 24.dp, top = 4.dp, bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                content = content,
            )
        }
    }
}

@Composable
fun BernNumberInput(
    target: String,
    label: String,
    value: Double,
    onCommit: (Double) -> Unit,
    min: Double?,
    max: Double?,
    step: Double,
    precision: Int,
    enabled: Boolean,
    labelHidden: Boolean,
    modifier: Modifier = Modifier,
) {
    val clampedPrecision = precision.coerceIn(0, 6)
    fun clampRound(raw: Double): Double {
        if (!raw.isFinite()) return value
        var v = raw
        if (min != null) v = maxOf(v, min)
        if (max != null) v = minOf(v, max)
        val factor = Math.pow(10.0, clampedPrecision.toDouble())
        return Math.round(v * factor) / factor
    }
    fun formatValue(raw: Double): String {
        return if (clampedPrecision == 0) Math.round(raw).toString()
        else String.format(java.util.Locale.US, "%.${clampedPrecision}f", raw)
    }
    var text by remember(value) { mutableStateOf(formatValue(value)) }
    val commitText = {
        val parsed = text.trim().toDoubleOrNull()
        if (parsed != null && parsed.isFinite()) {
            val next = clampRound(parsed)
            text = formatValue(next)
            onCommit(next)
        } else {
            text = formatValue(value)
        }
    }
    BernControl(
        target,
        "number_input",
        label,
        enabled = enabled,
        actions = BernControlActions(
            edit = { raw ->
                val parsed = raw.trim().toDoubleOrNull()
                if (parsed != null && parsed.isFinite()) onCommit(clampRound(parsed))
            },
            setNumber = { v -> if (v.isFinite()) onCommit(clampRound(v)) },
            value = { BernText.text(value) },
        ),
    )
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (!labelHidden) {
            Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        }
        FilledTonalIconButton(
            onClick = { onCommit(clampRound(value - step)) },
            enabled = enabled && (min == null || value > min),
        ) {
            Icon(BernIcons.get("minus"), contentDescription = "Decrease")
        }
        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            singleLine = true,
            enabled = enabled,
            keyboardOptions = KeyboardOptions(
                keyboardType = if (clampedPrecision > 0) KeyboardType.Decimal else KeyboardType.Number,
                imeAction = ImeAction.Done,
            ),
            keyboardActions = KeyboardActions(onDone = { commitText() }),
            modifier = Modifier
                .bernEditingFocus()
                .widthIn(min = 76.dp, max = 120.dp)
                .onFocusChanged { if (!it.isFocused) commitText() },
        )
        FilledTonalIconButton(
            onClick = { onCommit(clampRound(value + step)) },
            enabled = enabled && (max == null || value < max),
        ) {
            Icon(Icons.Filled.Add, contentDescription = "Increase")
        }
    }
}

@Composable
fun BernAlert(
    title: String,
    message: String?,
    actions: List<BernAlertActionSpec>,
    onDismiss: (() -> Unit)?,
) {
    if (!LocalBernPageVisible.current) return
    for (act in actions) {
        BernControl(
            act.target,
            "button",
            act.label,
            enabled = act.enabled,
            actions = BernControlActions(activate = act.onClick),
        )
    }
    val cancel = actions.firstOrNull { it.role == "cancel" }
    val nonCancel = actions.filter { it.role != "cancel" }
    AlertDialog(
        onDismissRequest = {
            if (onDismiss != null) onDismiss()
            else if (cancel != null && cancel.enabled) cancel.onClick()
        },
        title = { Text(title) },
        text = if (!message.isNullOrEmpty()) { { Text(message) } } else null,
        confirmButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (act in nonCancel) {
                    TextButton(
                        onClick = act.onClick,
                        enabled = act.enabled,
                        colors = if (act.role == "destructive") {
                            ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
                        } else {
                            ButtonDefaults.textButtonColors()
                        },
                    ) {
                        Text(act.label)
                    }
                }
            }
        },
        dismissButton = cancel?.let { c ->
            {
                TextButton(onClick = c.onClick, enabled = c.enabled) {
                    Text(c.label)
                }
            }
        },
    )
}

@Composable
fun BernSelectable(content: @Composable () -> Unit) {
    androidx.compose.foundation.text.selection.SelectionContainer {
        content()
    }
}

private fun bernFormatIsoDate(year: Long, month: Long, day: Long): String {
    val y = if (year in 1L..9999L) year else 2026L
    val m = month.coerceIn(1L, 12L)
    val d = day.coerceIn(1L, 31L)
    return String.format(java.util.Locale.US, "%04d-%02d-%02d", y, m, d)
}

private fun bernDateToUtcMillis(year: Long, month: Long, day: Long): Long {
    val cal = java.util.Calendar.getInstance(java.util.TimeZone.getTimeZone("UTC"))
    cal.clear()
    cal.set(
        (if (year in 1L..9999L) year else 2026L).toInt(),
        (month.coerceIn(1L, 12L) - 1L).toInt(),
        day.coerceIn(1L, 31L).toInt(),
    )
    return cal.timeInMillis
}

private fun bernUtcMillisToYmd(millis: Long): Triple<Long, Long, Long> {
    val cal = java.util.Calendar.getInstance(java.util.TimeZone.getTimeZone("UTC"))
    cal.timeInMillis = millis
    return Triple(
        cal.get(java.util.Calendar.YEAR).toLong(),
        (cal.get(java.util.Calendar.MONTH) + 1).toLong(),
        cal.get(java.util.Calendar.DAY_OF_MONTH).toLong(),
    )
}

private fun bernParseIsoDate(raw: String): Triple<Long, Long, Long>? {
    val parts = raw.trim().split("-")
    if (parts.size != 3) return null
    val y = parts[0].toLongOrNull() ?: return null
    val m = parts[1].toLongOrNull() ?: return null
    val d = parts[2].toLongOrNull() ?: return null
    if (y !in 1L..9999L || m !in 1L..12L || d !in 1L..31L) return null
    return bernUtcMillisToYmd(bernDateToUtcMillis(y, m, d))
}

private fun bernClampDate(
    value: Triple<Long, Long, Long>,
    minDate: Triple<Long, Long, Long>?,
    maxDate: Triple<Long, Long, Long>?,
): Triple<Long, Long, Long> {
    var cur = bernDateToUtcMillis(value.first, value.second, value.third)
    if (minDate != null) {
        val lo = bernDateToUtcMillis(minDate.first, minDate.second, minDate.third)
        if (cur < lo) cur = lo
    }
    if (maxDate != null) {
        val hi = bernDateToUtcMillis(maxDate.first, maxDate.second, maxDate.third)
        if (cur > hi) cur = hi
    }
    return bernUtcMillisToYmd(cur)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BernDatePicker(
    target: String,
    label: String,
    year: Long,
    month: Long,
    day: Long,
    onCommit: (Long, Long, Long) -> Unit,
    minDate: Triple<Long, Long, Long>? = null,
    maxDate: Triple<Long, Long, Long>? = null,
    enabled: Boolean = true,
    labelHidden: Boolean = false,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    BernControl(
        target,
        "date_picker",
        label,
        enabled = enabled,
        actions = BernControlActions(
            edit = { text ->
                val parsed = bernParseIsoDate(text)
                if (parsed != null) {
                    val clamped = bernClampDate(parsed, minDate, maxDate)
                    onCommit(clamped.first, clamped.second, clamped.third)
                }
            },
            value = { bernFormatIsoDate(year, month, day) },
        ),
    )
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (!labelHidden) {
            Text(label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
        }
        OutlinedButton(onClick = { open = true }, enabled = enabled) {
            Icon(Icons.Filled.DateRange, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(6.dp))
            Text(bernFormatIsoDate(year, month, day))
        }
    }
    if (open) {
        val pickerState = rememberDatePickerState(
            initialSelectedDateMillis = bernDateToUtcMillis(year, month, day),
        )
        DatePickerDialog(
            onDismissRequest = { open = false },
            confirmButton = {
                TextButton(onClick = {
                    val ms = pickerState.selectedDateMillis
                    if (ms != null) {
                        val clamped = bernClampDate(bernUtcMillisToYmd(ms), minDate, maxDate)
                        onCommit(clamped.first, clamped.second, clamped.third)
                    }
                    open = false
                }) { Text("OK") }
            },
            dismissButton = {
                TextButton(onClick = { open = false }) { Text("Cancel") }
            },
        ) {
            DatePicker(state = pickerState)
        }
    }
}

private fun bernClampTime(raw: Double, min: Double, max: Double, step: Double): Double {
    if (!raw.isFinite()) return min
    val s = kotlin.math.max(1.0, kotlin.math.round(step))
    val clamped = raw.coerceIn(min, max)
    val snapped = min + kotlin.math.round((clamped - min) / s) * s
    return kotlin.math.round(snapped).coerceIn(min, max)
}

private fun bernFormatTime(minutes: Double): String {
    val total = (if (minutes.isFinite()) kotlin.math.round(minutes) else 0.0).coerceIn(0.0, 1439.0).toInt()
    return String.format(java.util.Locale.US, "%02d:%02d", total / 60, total % 60)
}

private fun bernParseTime(raw: String): Double? {
    val trimmed = raw.trim()
    val colon = trimmed.indexOf(':')
    if (colon > 0) {
        val h = trimmed.substring(0, colon).trim().toIntOrNull()
        val m = trimmed.substring(colon + 1).trim().toIntOrNull()
        if (h != null && m != null && h in 0..23 && m in 0..59) {
            return (h * 60 + m).toDouble()
        }
    }
    return trimmed.toDoubleOrNull()?.takeIf { it.isFinite() }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BernTimePicker(
    target: String,
    label: String,
    minutes: Double,
    onCommit: (Double) -> Unit,
    minMinutes: Double = 0.0,
    maxMinutes: Double = 1439.0,
    step: Double = 1.0,
    enabled: Boolean = true,
    labelHidden: Boolean = false,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    val lo = minMinutes.coerceIn(0.0, 1439.0)
    val hi = maxMinutes.coerceIn(lo, 1439.0)
    val st = kotlin.math.round(step).coerceIn(1.0, 60.0)
    BernControl(
        target,
        "time_picker",
        label,
        enabled = enabled,
        actions = BernControlActions(
            edit = { text ->
                val parsed = bernParseTime(text)
                if (parsed != null) onCommit(bernClampTime(parsed, lo, hi, st))
            },
            setNumber = { v ->
                if (v.isFinite()) onCommit(bernClampTime(v, lo, hi, st))
            },
            value = { bernFormatTime(minutes) },
        ),
    )
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (!labelHidden) {
            Text(label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
        }
        OutlinedButton(onClick = { open = true }, enabled = enabled) {
            Text(bernFormatTime(minutes))
        }
    }
    if (open) {
        val current = bernClampTime(minutes, lo, hi, st).toInt()
        val state = rememberTimePickerState(initialHour = current / 60, initialMinute = current % 60, is24Hour = true)
        AlertDialog(
            onDismissRequest = { open = false },
            title = { Text(label) },
            text = { TimePicker(state = state) },
            confirmButton = {
                TextButton(onClick = {
                    val chosen = (state.hour * 60 + state.minute).toDouble()
                    onCommit(bernClampTime(chosen, lo, hi, st))
                    open = false
                }) { Text("OK") }
            },
            dismissButton = {
                TextButton(onClick = { open = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
fun BernEmptyState(
    title: String,
    message: String?,
    icon: ImageVector?,
    actions: @Composable RowScope.() -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (icon != null) {
            Icon(
                icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(44.dp),
            )
        }
        Text(
            title,
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
        if (!message.isNullOrEmpty()) {
            Text(
                message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            actions()
        }
    }
}

@Composable
fun BernBadge(
    content: String,
    tone: String,
    icon: ImageVector?,
) {
    val tint = when (tone) {
        "accent" -> bernPalette().role("accent")
        "success" -> bernPalette().role("status.success")
        "warning" -> bernPalette().role("status.warning")
        "error" -> bernPalette().role("status.error")
        else -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    val neutral = tone == "neutral"
    val bg = if (neutral) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.08f) else tint.copy(alpha = 0.14f)
    val border = if (neutral) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.14f) else tint.copy(alpha = 0.28f)
    Surface(
        shape = CircleShape,
        color = bg,
        border = BorderStroke(1.dp, border),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (icon != null) {
                Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(12.dp))
            }
            Text(
                content,
                style = MaterialTheme.typography.labelSmall,
                color = tint,
                maxLines = 1,
            )
        }
    }
}

private fun bernAvatarInitials(raw: String): String {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return "?"
    val words = trimmed.split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (words.size >= 2) {
        return "${words[0].first()}${words[1].first()}".uppercase()
    }
    return if (trimmed.length >= 2 && trimmed[0].code < 128 && trimmed[1].code < 128) {
        trimmed.substring(0, 2).uppercase()
    } else {
        trimmed.substring(0, 1).uppercase()
    }
}

@Composable
fun BernAvatar(
    label: String,
    name: String?,
    url: String?,
    size: Dp,
    rounded: Boolean,
) {
    val shape = if (rounded) RoundedCornerShape((size.value * 0.22f).coerceAtLeast(4f).dp) else CircleShape
    val palette = listOf(
        Color(0xFF3B82F6),
        Color(0xFF10B981),
        Color(0xFFF59E0B),
        Color(0xFF8B5CF6),
        Color(0xFFEC4899),
        Color(0xFF14B8A6),
    )
    var hash = 14695981039346656037UL
    for (b in label.encodeToByteArray()) {
        hash = (hash xor b.toUByte().toULong()) * 1099511628211UL
    }
    val tint = palette[(hash % palette.size.toULong()).toInt()]
    Box(
        modifier = Modifier
            .size(size)
            .clip(shape)
            .background(tint.copy(alpha = 0.22f))
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            bernAvatarInitials(label),
            color = tint,
            fontSize = (size.value * 0.38f).coerceAtLeast(10f).sp,
            maxLines = 1,
        )
        if (!name.isNullOrEmpty()) {
            BernImage(name, null, size, size, ContentScale.Crop)
        } else if (!url.isNullOrEmpty()) {
            BernImageURL(url, null, size, size, ContentScale.Crop)
        }
    }
}

data class BernTreeEntry<T, K>(val item: T, val key: K, val parent: K?)

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun <T, K> BernTreeView(
    target: String,
    label: String,
    entries: List<BernTreeEntry<T, K>>,
    selectedKey: K?,
    onSelect: ((K) -> Unit)?,
    externalExpanded: List<K>?,
    onExpandedChange: ((List<K>) -> Unit)?,
    onActivate: (() -> Unit)?,
    keyToString: (K) -> String,
    row: @Composable RowScope.(T) -> Unit,
) {
    var localExpanded by remember { mutableStateOf<List<K>>(emptyList()) }
    val expandedList = externalExpanded ?: localExpanded
    val setExpanded: (K, Boolean) -> Unit = { key, open ->
        val next = if (open) {
            if (expandedList.contains(key)) expandedList else expandedList + key
        } else {
            expandedList.filterNot { it == key }
        }
        if (onExpandedChange != null) onExpandedChange(next) else localExpanded = next
    }

    val known = remember(entries) { entries.map { it.key }.toSet() }
    val childrenMap = remember(entries) {
        val map = LinkedHashMap<K, MutableList<BernTreeEntry<T, K>>>()
        for (e in entries) {
            val p = e.parent
            if (p != null && known.contains(p) && p != e.key) {
                map.getOrPut(p) { mutableListOf() }.add(e)
            }
        }
        map
    }
    val roots = remember(entries) {
        entries.filter { e ->
            val p = e.parent
            p == null || !known.contains(p) || p == e.key
        }
    }
    data class FlatRow<T, K>(val entry: BernTreeEntry<T, K>, val depth: Int, val hasChildren: Boolean, val isOpen: Boolean)
    val visible = remember(entries, expandedList) {
        val expSet = expandedList.toSet()
        val out = mutableListOf<FlatRow<T, K>>()
        val visited = HashSet<K>()
        fun visit(list: List<BernTreeEntry<T, K>>, depth: Int) {
            for (e in list) {
                if (!visited.add(e.key)) continue
                val kids = childrenMap[e.key].orEmpty()
                val isOpen = expSet.contains(e.key)
                out.add(FlatRow(e, depth, kids.isNotEmpty(), isOpen))
                if (kids.isNotEmpty() && isOpen) visit(kids, depth + 1)
            }
        }
        visit(roots, 0)
        out
    }

    BernControl(
        target,
        "tree_view",
        label,
        actions = BernControlActions(
            activate = onActivate,
            edit = { cmd ->
                val idx = cmd.indexOf(':')
                if (idx > 0) {
                    val op = cmd.substring(0, idx).trim().lowercase()
                    val wanted = cmd.substring(idx + 1).trim()
                    val hit = entries.firstOrNull { keyToString(it.key) == wanted }
                    if (hit != null) {
                        when (op) {
                            "expand" -> setExpanded(hit.key, true)
                            "collapse" -> setExpanded(hit.key, false)
                            "toggle" -> setExpanded(hit.key, !expandedList.contains(hit.key))
                        }
                    }
                }
            },
            select = { wanted ->
                val hit = entries.firstOrNull { keyToString(it.key) == wanted }
                if (hit != null) {
                    onSelect?.invoke(hit.key)
                    true
                } else {
                    false
                }
            },
            value = { selectedKey?.let(keyToString) },
        ),
    )

    val accent = bernPalette().role("accent")
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .semantics { contentDescription = label },
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for (item in visible) {
            val isSel = selectedKey != null && selectedKey == item.entry.key
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(6.dp))
                    .background(if (isSel) accent.copy(alpha = 0.16f) else Color.Transparent)
                    .combinedClickable(
                        onClick = { onSelect?.invoke(item.entry.key) },
                        onDoubleClick = {
                            onSelect?.invoke(item.entry.key)
                            onActivate?.invoke()
                        },
                    )
                    .padding(start = (8 + item.depth * 18).dp, end = 8.dp, top = 5.dp, bottom = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (item.hasChildren) {
                    IconButton(
                        onClick = { setExpanded(item.entry.key, !item.isOpen) },
                        modifier = Modifier.size(24.dp),
                    ) {
                        Icon(
                            imageVector = if (item.isOpen) Icons.Filled.KeyboardArrowDown else Icons.AutoMirrored.Filled.KeyboardArrowRight,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                } else {
                    Spacer(Modifier.size(24.dp))
                }
                row(item.entry.item)
            }
        }
    }
}

@Composable
fun BernSplitPane(
    target: String?,
    vertical: Boolean,
    externalRatio: Double?,
    onRatioChange: ((Double) -> Unit)?,
    minFirst: Dp,
    minSecond: Dp,
    modifier: Modifier = Modifier,
    first: @Composable () -> Unit,
    second: @Composable () -> Unit,
) {
    var localRatio by remember { mutableStateOf(0.5) }
    val raw = externalRatio ?: localRatio
    val ratio = if (raw.isFinite()) raw.coerceIn(0.05, 0.95) else 0.5
    val writeRatio: (Double) -> Unit = { next ->
        val clamped = if (next.isFinite()) next.coerceIn(0.05, 0.95) else 0.5
        if (onRatioChange != null) onRatioChange(clamped) else localRatio = clamped
    }
    if (target != null) {
        BernControl(
            target,
            "split_pane",
            target,
            actions = BernControlActions(
                setNumber = { v -> writeRatio(v) },
                value = { String.format(java.util.Locale.US, "%.3f", ratio) },
            ),
        )
    }
    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = if (vertical) (minFirst + minSecond + 8.dp) else 140.dp),
    ) {
        val totalDp = if (vertical) maxHeight else maxWidth
        val usableDp = (totalDp - 8.dp).coerceAtLeast(1.dp)
        val minSum = minFirst + minSecond
        val (lo, hi) = if (usableDp <= minSum && minSum > 0.dp) {
            val share = (minFirst / minSum).toDouble().coerceIn(0.05, 0.95)
            share to share
        } else {
            val l = (minFirst / usableDp).toDouble().coerceIn(0.05, 0.90)
            val h = (1.0 - (minSecond / usableDp).toDouble()).coerceIn(l, 0.95)
            l to h
        }
        val frac = ratio.coerceIn(lo, hi).toFloat()
        val latestRatio by rememberUpdatedState(ratio)
        val latestWriteRatio by rememberUpdatedState(writeRatio)
        val dragMod = Modifier.pointerInput(vertical, usableDp, lo, hi) {
            var draggingRatio = latestRatio.coerceIn(lo, hi)
            detectDragGestures(
                onDragStart = {
                    draggingRatio = latestRatio.coerceIn(lo, hi)
                },
                onDrag = { change, dragAmount ->
                    change.consume()
                    val usablePx = with(this) { usableDp.toPx() }.coerceAtLeast(1f)
                    val delta = if (vertical) dragAmount.y else dragAmount.x
                    draggingRatio = (draggingRatio + (delta / usablePx).toDouble()).coerceIn(lo, hi)
                    latestWriteRatio(draggingRatio)
                },
            )
        }
        if (vertical) {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxWidth().weight(frac)) {
                    CompositionLocalProvider(LocalBernFlex provides null) { first() }
                }
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(8.dp)
                        .then(dragMod),
                    contentAlignment = Alignment.Center,
                ) { HorizontalDivider() }
                Box(Modifier.fillMaxWidth().weight(1f - frac)) {
                    CompositionLocalProvider(LocalBernFlex provides null) { second() }
                }
            }
        } else {
            Row(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxHeight().weight(frac)) {
                    CompositionLocalProvider(LocalBernFlex provides null) { first() }
                }
                Box(
                    Modifier
                        .fillMaxHeight()
                        .width(8.dp)
                        .then(dragMod),
                    contentAlignment = Alignment.Center,
                ) { VerticalDivider() }
                Box(Modifier.fillMaxHeight().weight(1f - frac)) {
                    CompositionLocalProvider(LocalBernFlex provides null) { second() }
                }
            }
        }
    }
}

@Composable
fun <T> BernReorderable(
    target: String,
    label: String,
    items: List<T>,
    moveButtons: Boolean = true,
    onMove: (Long, Long) -> Unit,
    row: @Composable RowScope.(T) -> Unit,
) {
    var draggingIndex by remember { mutableStateOf<Int?>(null) }
    var dragOffset by remember { mutableStateOf(0f) }
    val commitMove: (Int, Int) -> Unit = { from, to ->
        if (from in items.indices && to in items.indices && from != to) {
            onMove(from.toLong(), to.toLong())
        }
    }
    BernControl(
        target,
        "reorderable",
        label,
        actions = BernControlActions(
            edit = { raw ->
                val parts = raw.trim().replace("->", ":").split(":")
                if (parts.size == 2) {
                    val a = parts[0].trim().toIntOrNull()
                    val b = parts[1].trim().toIntOrNull()
                    if (a != null && b != null) commitMove(a, b)
                }
            },
            value = { items.size.toString() },
        ),
    )
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .semantics { contentDescription = label },
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        items.forEachIndexed { index, item ->
            val active = draggingIndex == index
            Surface(
                shape = RoundedCornerShape(8.dp),
                color = MaterialTheme.colorScheme.onSurface.copy(alpha = if (active) 0.10f else 0.04f),
                modifier = Modifier
                    .fillMaxWidth()
                    .offset { androidx.compose.ui.unit.IntOffset(0, if (active) dragOffset.toInt() else 0) },
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.Menu,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier
                            .size(20.dp)
                            .pointerInput(index, items.size) {
                                detectVerticalDragGestures(
                                    onDragStart = {
                                        draggingIndex = index
                                        dragOffset = 0f
                                    },
                                    onDragEnd = {
                                        val steps = kotlin.math.round(dragOffset / 100f).toInt()
                                        val dest = (index + steps).coerceIn(0, (items.size - 1).coerceAtLeast(0))
                                        draggingIndex = null
                                        dragOffset = 0f
                                        commitMove(index, dest)
                                    },
                                    onDragCancel = {
                                        draggingIndex = null
                                        dragOffset = 0f
                                    },
                                    onVerticalDrag = { change, amount ->
                                        change.consume()
                                        dragOffset += amount
                                    },
                                )
                            },
                    )
                    Row(
                        modifier = Modifier.weight(1f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        row(item)
                    }
                    if (moveButtons) {
                        IconButton(
                            onClick = { commitMove(index, index - 1) },
                            enabled = index > 0,
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Filled.KeyboardArrowUp, contentDescription = null, modifier = Modifier.size(16.dp))
                        }
                        IconButton(
                            onClick = { commitMove(index, index + 1) },
                            enabled = index + 1 < items.size,
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Filled.KeyboardArrowDown, contentDescription = null, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BernBottomSheet(
    detents: String,
    dragIndicator: Boolean,
    onDismiss: (() -> Unit)?,
    content: @Composable ColumnScope.() -> Unit,
) {
    if (!LocalBernPageVisible.current) return
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = detents == "large")
    ModalBottomSheet(
        onDismissRequest = { onDismiss?.invoke() },
        sheetState = sheetState,
        dragHandle = if (dragIndicator) {
            { BottomSheetDefaults.DragHandle() }
        } else {
            null
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 12.dp)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            content = content,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BernRefreshable(
    target: String,
    refreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    BernControl(
        target,
        "refreshable",
        target,
        actions = BernControlActions(
            activate = onRefresh,
            value = { if (refreshing) "refreshing" else "idle" },
        ),
    )
    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = onRefresh,
        modifier = modifier.fillMaxWidth(),
    ) {
        CompositionLocalProvider(LocalBernFlex provides null) { content() }
    }
}
// @bern:wear-skip-end
