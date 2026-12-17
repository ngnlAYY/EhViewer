//! `SignIn` screen placement, in continuous logical dp, not rendered pixels.
//!
//! Compact and medium both use `!windowSizeClass.isExpanded`; no numeric breakpoint is inferred.
//!
//! Measurement boundary: first call [`measurement_constraints`], measure widgets
//! at those widths, then call [`layout`]. Heights include actual widget layout
//! allocation, not guessed Material minimums. Warning measurements exclude
//! modifier padding. Field measurements include supporting area/internal gaps;
//! supporting text offset is unknown, so this module emits no supporting-text rect.
//! Insets are effective physical system-bar padding after ancestor consumption.
//!
//! This is a logical layout model, not a measurement engine or proof of device parity.
//! Density rounding, integer weight remainders/alignment, painted/touch bounds,
//! typography, resource resolution, IME, gestures and rendering remain caller gates.

mod placement;
mod types;
mod validation;

pub use types::{
    Action, ButtonPlacement, Dimensions, Direction, FieldMetrics, FieldPlacement, Input, Insets,
    LayoutError, MeasurementConstraints, Metrics, Plan, Rect, Size, WidthClass,
};

use placement::{compact_plan, expanded_plan, expanded_slots, finish_plan};
use validation::{extent, validate_input, validate_metrics};

// Inline constants are sign-in screen dimensions, not Material tokens.
const FIELD_BOTTOM_PADDING: f64 = 16.0; // thenIf(!showError).padding(bottom)
const WARNING_TOP_PADDING: [f64; 2] = [24.0, 12.0]; // compact only
const BUTTON_PADDING: f64 = 4.0;
const ROW_GAP: f64 = 8.0; // compact secondary spacedBy; spacers
const EXPANDED_BUTTON_WIDTH: f64 = 128.0; // padding BEFORE width
const EXPANDED_WARNING_MAX: f64 = 360.0;

/// Publish logical-dp widths before caller measures wrapping.
/// `width` clamps to incoming constraints; `widthIn` is a cap, not a forced width.
/// Expanded caption consumes width first; form fills the remainder, even if zero.
///
/// # Errors
/// Rejects invalid inputs, unsupported zero logo intrinsic size, overflowing padding
/// or spinner measurement outside Box constraints.
pub fn measurement_constraints(input: &Input) -> Result<MeasurementConstraints, LayoutError> {
    validate_input(input)?;
    let keyline = input.dimensions.keyline_margin;
    let bars = extent(input.insets.left + input.insets.right)?;
    let padding = extent(2.0 * keyline)?;
    let body_width = ((input.viewport.width - bars).max(0.0) - padding).max(0.0);
    let expanded = input.width_class == WidthClass::Expanded;
    let caption_width = expanded.then(|| body_width.min(input.dimensions.caption_width));
    let form_width = caption_width.map(|caption| body_width - caption);
    let field_parent = form_width.unwrap_or(body_width);
    let warning_parent = caption_width.map_or(body_width, |width| (width - padding).max(0.0));
    let logo_parent = warning_parent;
    let logo_width = (logo_parent - padding)
        .max(0.0)
        .min(input.intrinsic_logo.width);
    let logo_height =
        extent(input.intrinsic_logo.height * (logo_width / input.intrinsic_logo.width))?;
    let button_widths = if expanded {
        let slots = expanded_slots(field_parent);
        let first = (slots[0] - 2.0 * BUTTON_PADDING).max(0.0);
        let second = (slots[1] - 2.0 * BUTTON_PADDING).max(0.0);
        [first, second, first, second]
    } else {
        let primary = (body_width / 2.0 - 2.0 * BUTTON_PADDING).max(0.0);
        let secondary = ((body_width - 2.0 * BUTTON_PADDING).max(0.0) - ROW_GAP).max(0.0) / 2.0;
        [primary, primary, secondary, secondary]
    };
    Ok(MeasurementConstraints {
        body_width,
        field_width: field_parent.min(input.dimensions.single_max_width),
        warning_max_width: warning_parent.min(if expanded {
            EXPANDED_WARNING_MAX
        } else {
            input.dimensions.single_max_width
        }),
        button_widths,
        caption_width,
        form_width,
        logo: Size {
            width: logo_width,
            height: logo_height,
        },
    })
}

/// Place compact/medium Column or shared expanded Row, using supplied
/// measurements. Returned content rects are translated by one clamped scroll;
/// spinner is centered in unscrolled outer Box. No device or gesture proof implied.
///
/// # Errors
/// Rejects invalid inputs, inconsistent field error/support measurements, warning
/// measurements wider than published cap, unsupported logo intrinsic size,
/// oversized spinner, and derived arithmetic overflow. Measurements at wrong
/// widths cannot be detected from heights alone; caller must honor preflight widths.
pub fn layout(input: &Input, metrics: &Metrics) -> Result<Plan, LayoutError> {
    let constraints = measurement_constraints(input)?;
    validate_metrics(metrics, constraints)?;
    let plan = if input.width_class == WidthClass::Expanded {
        expanded_plan(input, metrics, constraints)?
    } else {
        compact_plan(input, metrics, constraints)?
    };
    finish_plan(input, plan)
}
