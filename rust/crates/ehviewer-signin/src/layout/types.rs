//! Types and error contracts for logical `SignIn` layout placement.

/// Width class supplied by caller; resource qualifiers are independent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthClass {
    /// Compact class uses vertical Column.
    Compact,
    /// Medium class also uses vertical Column.
    Medium,
    /// Expanded class uses one horizontally split, vertically scrolling Row.
    Expanded,
}

/// Layout direction inherited by containers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Logical start lies at physical left.
    Ltr,
    /// Logical start lies at physical right; composition order is unchanged.
    Rtl,
}

/// Caller-resolved resource values, independent of width class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimensions {
    /// `keyline_margin`: outer, logo and expanded-caption padding; compact spacer.
    pub keyline_margin: f64,
    /// `single_max_width`: preferred field width and compact warning width cap.
    pub single_max_width: f64,
    /// `signinscreen_landscape_caption_frame_width`: preferred caption width.
    pub caption_width: f64,
}

impl Dimensions {
    /// 480,16,260 dp.
    pub const DEFAULT: Self = Self {
        keyline_margin: 16.0,
        single_max_width: 260.0,
        caption_width: 480.0,
    };

    /// 24,480 dp; caption inherits 480.
    /// This preset does not select the expanded width class.
    pub const SW600: Self = Self {
        keyline_margin: 24.0,
        single_max_width: 480.0,
        caption_width: 480.0,
    };
}

/// Finite, nonnegative logical-dp size. Layout functions validate public fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: f64,
    /// Vertical extent.
    pub height: f64,
}

/// Physical viewport-space layout rectangle; offscreen/overflow coordinates allowed.
/// This is allocation, not painted pixels or a hit-test region.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Physical left coordinate (may be negative after RTL padding/scroll).
    pub x: f64,
    /// Top coordinate (may be negative after scroll).
    pub y: f64,
    /// Allocated width, excluding padding unless documented otherwise.
    pub width: f64,
    /// Allocated height, excluding padding unless documented otherwise.
    pub height: f64,
}

/// Effective unconsumed physical system-bar insets, not raw OS or IME insets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// Physical left padding, independent of layout direction.
    pub left: f64,
    /// Top padding, inside the scrolling child.
    pub top: f64,
    /// Physical right padding, independent of layout direction.
    pub right: f64,
    /// Bottom padding, inside the scrolling child.
    pub bottom: f64,
}

/// Container inputs; supplied rather than inferred from a device or breakpoint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// Allocated outer unscrolled Box size; scrolling child fills this size.
    pub viewport: Size,
    /// Explicit caller-selected width class.
    pub width_class: WidthClass,
    /// Effective resource values resolved by caller.
    pub dimensions: Dimensions,
    /// Inherited layout direction.
    pub direction: Direction,
    /// Effective unconsumed system-bar padding.
    pub insets: Insets,
    /// Requested nonnegative vertical scroll; clamped to computed shared range.
    pub scroll: f64,
    /// Positive intrinsic painter size; the sign-in vector is 108×108 dp.
    pub intrinsic_logo: Size,
    /// Actual measured spinner allocation when visible; `None` when hidden.
    /// Must fit outer Box constraints. No Material spinner size is assumed.
    pub spinner: Option<Size>,
}

/// Constraints published before caller performs text/widget measurement.
/// Vertical children have unbounded maximum height under vertical scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasurementConstraints {
    /// Exact available body width after system bars and outer keyline padding.
    pub body_width: f64,
    /// Preferred field width clamped by parent (`width`, not `requiredWidth`).
    pub field_width: f64,
    /// Warning maximum width; actual caller-measured text can be narrower.
    pub warning_max_width: f64,
    /// Button widget widths in order (primary pair, then webview/guest).
    pub button_widths: [f64; 4],
    /// Expanded caption allocation including caption padding; absent otherwise.
    pub caption_width: Option<f64>,
    /// Expanded form allocation, filling width remaining after caption.
    pub form_width: Option<f64>,
    /// Logo allocation excluding its keyline padding; intrinsic aspect ratio retained.
    pub logo: Size,
}

/// A complete field measurement, not an invented Material text-field size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMetrics {
    /// Complete widget height including supporting area and internal gaps if shown;
    /// excludes the optional 16dp external bottom padding.
    pub height: f64,
    /// Canonical `showUsernameError` / `showPasswordError` state.
    pub show_error: bool,
    /// Measured supporting text height, for validation/provenance only.
    /// Must be `Some` exactly when error shown, and cannot exceed widget height.
    /// Zero is valid text height and does not mean error absent.
    pub supporting_text_height: Option<f64>,
}

/// Caller-measured values at [`measurement_constraints`](super::measurement_constraints)'s widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Username field allocation.
    pub username: FieldMetrics,
    /// Password field allocation.
    pub password: FieldMetrics,
    /// Warning text sizes in order, excluding top padding (24/12
    /// compact, none expanded). Width must not exceed published cap.
    pub warnings: [Size; 2],
    /// Full widget heights at published button widths in order;
    /// includes actual Material layout allocation, excludes modifier padding.
    pub button_heights: [f64; 4],
}

/// Action identity; model changes no interactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open registration URL.
    Register,
    /// Run sign-in action.
    SignIn,
    /// Navigate `WebView` sign-in destination.
    WebView,
    /// Run guest-mode action.
    Guest,
}

/// Field allocation and external padding slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldPlacement {
    /// Complete measured field, including its supporting area.
    pub widget: Rect,
    /// Field plus optional 16dp bottom padding; no padding when error shown.
    pub slot: Rect,
}

/// Button allocation and horizontal padding slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonPlacement {
    /// Action; array stays in composition order, including RTL.
    pub action: Action,
    /// Widget allocation at caller-measured height.
    pub widget: Rect,
    /// Padding wrapper allocation; compact secondary buttons have no wrapper.
    pub slot: Rect,
}

/// One deterministic viewport-space placement plan; scroll moves all content
/// including system-bar padding together. Only spinner remains unscrolled.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Constraints used for supplied measurements.
    pub constraints: MeasurementConstraints,
    /// Outer viewport clipping boundary; no inset/IME/hit-test clipping is invented.
    pub viewport: Rect,
    /// Whole shared scrolling content including system bars and outer keyline padding.
    pub scroll_content: Rect,
    /// Scrolling Column/Row, excluding outer keyline/system-bar padding.
    pub body: Rect,
    /// Expanded caption Column including its own keyline padding.
    pub caption: Option<Rect>,
    /// Expanded form Column; absent in compact/medium (no such screen container).
    pub form: Option<Rect>,
    /// Image allocation excluding logo padding.
    pub logo: Rect,
    /// Image plus keyline padding.
    pub logo_slot: Rect,
    /// Username widget and external padding.
    pub username: FieldPlacement,
    /// Password widget and external padding.
    pub password: FieldPlacement,
    /// Warning text allocations, excluding modifier padding.
    pub warnings: [Rect; 2],
    /// Primary Row including compact-only top keyline padding.
    pub primary_row: Rect,
    /// Secondary Row including compact-only horizontal 4dp padding.
    pub secondary_row: Rect,
    /// Composition order: compact register/sign-in, expanded sign-in/register,
    /// then webview/guest. RTL alters physical placement, not array order.
    pub buttons: [ButtonPlacement; 4],
    /// Outer-Box-centered measured spinner when visible.
    pub spinner: Option<Rect>,
    /// Maximum shared scroll; zero when padded content fits viewport.
    pub max_scroll: f64,
    /// Requested scroll clamped to `[0, max_scroll]`.
    pub scroll: f64,
}

/// Invalid or unsupported measurement/input boundary; never silently guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// Named input/measurement must be finite and nonnegative.
    InvalidNumber(&'static str),
    /// Field error/support state mismatch or supporting text exceeds full height.
    InvalidField(&'static str),
    /// Actual warning width exceeds its published constraint.
    WarningTooWide,
    /// Caller-supplied spinner did not fit its outer Box constraints.
    SpinnerTooLarge,
    /// Zero/unspecified intrinsic painter dimensions not modeled.
    UnsupportedLogoIntrinsic,
    /// Finite inputs overflowed a derived allocation or coordinate.
    ArithmeticOverflow,
}
