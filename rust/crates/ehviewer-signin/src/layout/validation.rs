//! Input and metric boundary validation for `SignIn` layout placement.

use super::types::{FieldMetrics, Input, LayoutError, MeasurementConstraints, Metrics};

pub(super) fn number(value: f64, name: &'static str) -> Result<(), LayoutError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(LayoutError::InvalidNumber(name))
    }
}

pub(super) fn extent(value: f64) -> Result<f64, LayoutError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(LayoutError::ArithmeticOverflow)
    }
}

pub(super) fn validate_input(input: &Input) -> Result<(), LayoutError> {
    for (value, name) in [
        (input.viewport.width, "viewport.width"),
        (input.viewport.height, "viewport.height"),
        (input.dimensions.keyline_margin, "keyline_margin"),
        (input.dimensions.single_max_width, "single_max_width"),
        (input.dimensions.caption_width, "caption_width"),
        (input.insets.left, "insets.left"),
        (input.insets.top, "insets.top"),
        (input.insets.right, "insets.right"),
        (input.insets.bottom, "insets.bottom"),
        (input.scroll, "scroll"),
        (input.intrinsic_logo.width, "intrinsic_logo.width"),
        (input.intrinsic_logo.height, "intrinsic_logo.height"),
    ] {
        number(value, name)?;
    }
    if input.intrinsic_logo.width == 0.0 || input.intrinsic_logo.height == 0.0 {
        return Err(LayoutError::UnsupportedLogoIntrinsic);
    }
    if let Some(size) = input.spinner {
        number(size.width, "spinner.width")?;
        number(size.height, "spinner.height")?;
        if size.width > input.viewport.width || size.height > input.viewport.height {
            return Err(LayoutError::SpinnerTooLarge);
        }
    }
    Ok(())
}

fn validate_field(field: FieldMetrics, name: &'static str) -> Result<(), LayoutError> {
    number(field.height, name)?;
    if let Some(height) = field.supporting_text_height {
        number(height, "supporting_text_height")?;
        if height > field.height {
            return Err(LayoutError::InvalidField(name));
        }
    }
    if field.show_error != field.supporting_text_height.is_some() {
        return Err(LayoutError::InvalidField(name));
    }
    Ok(())
}

pub(super) fn validate_metrics(
    metrics: &Metrics,
    widths: MeasurementConstraints,
) -> Result<(), LayoutError> {
    validate_field(metrics.username, "username")?;
    validate_field(metrics.password, "password")?;
    for warning in metrics.warnings {
        number(warning.width, "warning.width")?;
        number(warning.height, "warning.height")?;
        if warning.width > widths.warning_max_width {
            return Err(LayoutError::WarningTooWide);
        }
    }
    for height in metrics.button_heights {
        number(height, "button.height")?;
    }
    Ok(())
}
