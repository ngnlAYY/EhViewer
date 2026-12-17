//! Placement geometry for compact/medium and expanded `SignIn` layouts.

use super::types::{
    Action, ButtonPlacement, Direction, FieldMetrics, FieldPlacement, Input, LayoutError,
    MeasurementConstraints, Metrics, Plan, Rect, Size, WidthClass,
};
use super::validation::extent;
use super::{
    BUTTON_PADDING, EXPANDED_BUTTON_WIDTH, FIELD_BOTTOM_PADDING, ROW_GAP, WARNING_TOP_PADDING,
};

pub(super) fn expanded_slots(width: f64) -> [f64; 2] {
    // Row measures unweighted children sequentially with remaining max width.
    // Each wrapper is padding(4)+width(128)+padding(4), NOT width(128) incl padding.
    let first = width.min(EXPANDED_BUTTON_WIDTH + 2.0 * BUTTON_PADDING);
    let second = (width - first).min(EXPANDED_BUTTON_WIDTH + 2.0 * BUTTON_PADDING);
    [first, second]
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn field_slot_height(field: FieldMetrics) -> f64 {
    field.height
        + if field.show_error {
            0.0
        } else {
            FIELD_BOTTOM_PADDING
        }
}

fn field_placement(field: FieldMetrics, width: f64, parent: Rect, y: f64) -> FieldPlacement {
    let x = parent.x + (parent.width - width) / 2.0;
    FieldPlacement {
        widget: rect(x, y, width, field.height),
        slot: rect(x, y, width, field_slot_height(field)),
    }
}

fn logo_placement(size: Size, keyline: f64, parent: Rect, y: f64) -> (Rect, Rect) {
    let slot_width = (size.width + 2.0 * keyline).min(parent.width);
    let x = parent.x + (parent.width - slot_width) / 2.0;
    (
        rect(x + keyline, y + keyline, size.width, size.height),
        rect(x, y, slot_width, size.height + 2.0 * keyline),
    )
}

fn buttons(
    input: &Input,
    widths: MeasurementConstraints,
    metrics: &Metrics,
    primary: Rect,
    secondary: Rect,
) -> [ButtonPlacement; 4] {
    let expanded = input.width_class == WidthClass::Expanded;
    let actions = if expanded {
        [
            Action::SignIn,
            Action::Register,
            Action::WebView,
            Action::Guest,
        ]
    } else {
        [
            Action::Register,
            Action::SignIn,
            Action::WebView,
            Action::Guest,
        ]
    };
    core::array::from_fn(|index| {
        let row = if index < 2 { primary } else { secondary };
        let second = index % 2 == 1;
        let (slot_x, slot_width, pad, y) = if expanded {
            let slots = expanded_slots(row.width);
            (
                row.x + if second { slots[0] } else { 0.0 },
                slots[usize::from(second)],
                BUTTON_PADDING,
                row.y,
            )
        } else if index < 2 {
            let slot_width = row.width / 2.0;
            (
                row.x + if second { slot_width } else { 0.0 },
                slot_width,
                BUTTON_PADDING,
                row.y + input.dimensions.keyline_margin,
            )
        } else {
            let inner = (row.width - 2.0 * BUTTON_PADDING).max(0.0);
            let gap = ROW_GAP.min(inner);
            (
                row.x
                    + BUTTON_PADDING
                    + if second {
                        widths.button_widths[index] + gap
                    } else {
                        0.0
                    },
                widths.button_widths[index],
                0.0,
                row.y,
            )
        };
        ButtonPlacement {
            action: actions[index],
            widget: rect(
                slot_x + pad,
                y,
                widths.button_widths[index],
                metrics.button_heights[index],
            ),
            slot: rect(slot_x, y, slot_width, metrics.button_heights[index]),
        }
    })
}

pub(super) fn compact_plan(
    input: &Input,
    metrics: &Metrics,
    widths: MeasurementConstraints,
) -> Result<Plan, LayoutError> {
    let keyline = input.dimensions.keyline_margin;
    let width = widths.body_width;
    let body = rect(0.0, 0.0, width, 0.0);
    let (logo, logo_slot) = logo_placement(widths.logo, keyline, body, 0.0);
    let username = field_placement(metrics.username, widths.field_width, body, logo_slot.height);
    let password = field_placement(
        metrics.password,
        widths.field_width,
        body,
        username.slot.y + username.slot.height,
    );
    let first_y = password.slot.y + password.slot.height + WARNING_TOP_PADDING[0];
    let first = rect(
        (width - metrics.warnings[0].width) / 2.0,
        first_y,
        metrics.warnings[0].width,
        metrics.warnings[0].height,
    );
    let second = rect(
        (width - metrics.warnings[1].width) / 2.0,
        first_y + first.height + WARNING_TOP_PADDING[1],
        metrics.warnings[1].width,
        metrics.warnings[1].height,
    );
    // Spacer(keyline), then Row.padding(top=keyline).
    let primary_row = rect(
        0.0,
        second.y + second.height + keyline,
        width,
        keyline + metrics.button_heights[0].max(metrics.button_heights[1]),
    );
    let secondary_row = rect(
        0.0,
        primary_row.y + primary_row.height,
        width,
        metrics.button_heights[2].max(metrics.button_heights[3]),
    );
    let natural_height = extent(secondary_row.y + secondary_row.height)?;
    Ok(Plan {
        constraints: widths,
        viewport: Rect::default(),
        scroll_content: Rect::default(),
        body: rect(0.0, 0.0, width, natural_height),
        caption: None,
        form: None,
        logo,
        logo_slot,
        username,
        password,
        warnings: [first, second],
        primary_row,
        secondary_row,
        buttons: buttons(input, widths, metrics, primary_row, secondary_row),
        spinner: None,
        max_scroll: 0.0,
        scroll: 0.0,
    })
}

pub(super) fn expanded_plan(
    input: &Input,
    metrics: &Metrics,
    widths: MeasurementConstraints,
) -> Result<Plan, LayoutError> {
    let keyline = input.dimensions.keyline_margin;
    let caption_width = widths
        .caption_width
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let form_width = widths.form_width.ok_or(LayoutError::ArithmeticOverflow)?;
    let caption_inner = rect(
        keyline,
        keyline,
        (caption_width - 2.0 * keyline).max(0.0),
        0.0,
    );
    let (logo, logo_slot) = logo_placement(widths.logo, keyline, caption_inner, keyline);
    let first = rect(
        caption_inner.x + (caption_inner.width - metrics.warnings[0].width) / 2.0,
        logo_slot.y + logo_slot.height,
        metrics.warnings[0].width,
        metrics.warnings[0].height,
    );
    let second = rect(
        caption_inner.x + (caption_inner.width - metrics.warnings[1].width) / 2.0,
        first.y + first.height,
        metrics.warnings[1].width,
        metrics.warnings[1].height,
    );
    let caption_height = extent(second.y + second.height + keyline)?;
    let form = rect(caption_width, 0.0, form_width, 0.0);
    let username = field_placement(metrics.username, widths.field_width, form, 0.0);
    let password = field_placement(
        metrics.password,
        widths.field_width,
        form,
        username.slot.height,
    );
    let slots = expanded_slots(form_width);
    let row_width = slots[0] + slots[1];
    let row_x = form.x + (form_width - row_width) / 2.0;
    let primary_row = rect(
        row_x,
        password.slot.y + password.slot.height + ROW_GAP,
        row_width,
        metrics.button_heights[0].max(metrics.button_heights[1]),
    );
    let secondary_row = rect(
        row_x,
        primary_row.y + primary_row.height + ROW_GAP,
        row_width,
        metrics.button_heights[2].max(metrics.button_heights[3]),
    );
    let form_height = extent(secondary_row.y + secondary_row.height)?;
    let body = rect(0.0, 0.0, widths.body_width, caption_height.max(form_height));
    Ok(Plan {
        constraints: widths,
        viewport: Rect::default(),
        scroll_content: Rect::default(),
        body,
        caption: Some(rect(0.0, 0.0, caption_width, caption_height)),
        form: Some(rect(form.x, 0.0, form_width, form_height)),
        logo,
        logo_slot,
        username,
        password,
        warnings: [first, second],
        primary_row,
        secondary_row,
        buttons: buttons(input, widths, metrics, primary_row, secondary_row),
        spinner: None,
        max_scroll: 0.0,
        scroll: 0.0,
    })
}

fn shift_y(rect: &mut Rect, offset: f64) {
    rect.y += offset;
}

pub(super) fn finish_plan(input: &Input, mut plan: Plan) -> Result<Plan, LayoutError> {
    let keyline = input.dimensions.keyline_margin;
    let bars_y = extent(input.insets.top + input.insets.bottom)?;
    let min_height = (input.viewport.height - bars_y - 2.0 * keyline).max(0.0);
    plan.body.height = plan.body.height.max(min_height);
    // Row's cross-axis min-height survives verticalScroll; each column centers
    // within max(natural children heights, viewport minus nested padding).
    if let (Some(caption), Some(form)) = (plan.caption.as_mut(), plan.form.as_mut()) {
        let caption_y = (plan.body.height - caption.height) / 2.0;
        let form_y = (plan.body.height - form.height) / 2.0;
        for child in [
            caption,
            &mut plan.logo,
            &mut plan.logo_slot,
            &mut plan.warnings[0],
        ] {
            shift_y(child, caption_y);
        }
        shift_y(&mut plan.warnings[1], caption_y);
        for child in [
            form,
            &mut plan.username.widget,
            &mut plan.username.slot,
            &mut plan.password.widget,
            &mut plan.password.slot,
            &mut plan.primary_row,
            &mut plan.secondary_row,
        ] {
            shift_y(child, form_y);
        }
        for button in &mut plan.buttons {
            shift_y(&mut button.widget, form_y);
            shift_y(&mut button.slot, form_y);
        }
    }
    let content_height = extent(plan.body.height + 2.0 * keyline + bars_y)?;
    plan.max_scroll = (content_height - input.viewport.height).max(0.0);
    plan.scroll = input.scroll.min(plan.max_scroll);
    let inset_width = (input.viewport.width - input.insets.left - input.insets.right).max(0.0);
    // Insets place at physical left; ordinary padding uses placeRelative, including
    // overflowing start padding when available width is smaller than both pads.
    let x = input.insets.left
        + match input.direction {
            Direction::Ltr => keyline,
            Direction::Rtl => inset_width - plan.body.width - keyline,
        };
    let y = input.insets.top + keyline - plan.scroll;
    let body_width = plan.body.width;
    for child in [
        &mut plan.body,
        &mut plan.logo,
        &mut plan.logo_slot,
        &mut plan.username.widget,
        &mut plan.username.slot,
        &mut plan.password.widget,
        &mut plan.password.slot,
        &mut plan.primary_row,
        &mut plan.secondary_row,
    ]
    .into_iter()
    .chain(plan.caption.iter_mut())
    .chain(plan.form.iter_mut())
    .chain(plan.warnings.iter_mut())
    {
        place(child, input.direction, body_width, x, y)?;
    }
    for button in &mut plan.buttons {
        place(&mut button.widget, input.direction, body_width, x, y)?;
        place(&mut button.slot, input.direction, body_width, x, y)?;
    }
    plan.viewport = rect(0.0, 0.0, input.viewport.width, input.viewport.height);
    plan.scroll_content = rect(0.0, -plan.scroll, input.viewport.width, content_height);
    plan.spinner = input.spinner.map(|size| {
        rect(
            (input.viewport.width - size.width) / 2.0,
            (input.viewport.height - size.height) / 2.0,
            size.width,
            size.height,
        )
    });
    Ok(plan)
}

fn place(
    rect: &mut Rect,
    direction: Direction,
    body_width: f64,
    x: f64,
    y: f64,
) -> Result<(), LayoutError> {
    rect.x = x + match direction {
        Direction::Ltr => rect.x,
        Direction::Rtl => body_width - rect.x - rect.width,
    };
    rect.y += y;
    if [
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        rect.x + rect.width,
        rect.y + rect.height,
    ]
    .iter()
    .all(|value| value.is_finite())
    {
        Ok(())
    } else {
        Err(LayoutError::ArithmeticOverflow)
    }
}
