//! The tone rules of each role of the default (tonal spot) scheme.

use crate::color::Role;

/// The tonal palette a role draws its color from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Palette {
    Primary,
    Secondary,
    Tertiary,
    Neutral,
    NeutralVariant,
    Error,
}

/// The color a role must contrast with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Backdrop {
    /// The brightest surface of a dark scheme, the dimmest of a light one.
    HighestSurface,
    /// Another role.
    Role(Role),
}

/// How a role keeps its distance from the colors behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Relation {
    /// The background.
    pub(super) backdrop: Backdrop,
    /// A second background; the role must contrast with both.
    pub(super) second: Option<Role>,
    /// The contrast ratio to reach.
    pub(super) ratio: f64,
}

/// Which role of a pair is the one nearer the background in tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Polarity {
    /// The first role in every scheme.
    Nearer,
    /// The first role in a light scheme, the second in a dark one.
    Lighter,
}

/// Two roles whose tones are at least [`PAIR_DELTA`] apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pair {
    pub(super) first: Role,
    pub(super) second: Role,
    pub(super) polarity: Polarity,
    /// Whether a far role in the middle tones moves the near one with it.
    pub(super) stay_together: bool,
}

impl Pair {
    const fn nearer(first: Role, second: Role) -> Self {
        Self {
            first,
            second,
            polarity: Polarity::Nearer,
            stay_together: false,
        }
    }

    const fn lighter(first: Role, second: Role) -> Self {
        Self {
            first,
            second,
            polarity: Polarity::Lighter,
            stay_together: true,
        }
    }
}

/// The least tone distance within a [`Pair`].
pub(super) const PAIR_DELTA: f64 = 10.0;

/// The tone rule of one role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spec {
    pub(super) palette: Palette,
    /// The starting tone in a dark scheme.
    pub(super) dark: f64,
    /// The starting tone in a light scheme.
    pub(super) light: f64,
    pub(super) relation: Option<Relation>,
    pub(super) pair: Option<Pair>,
}

/// A role at fixed tones.
const fn fixed(palette: Palette, dark: f64, light: f64) -> Spec {
    Spec {
        palette,
        dark,
        light,
        relation: None,
        pair: None,
    }
}

/// A role that contrasts with `backdrop` by `ratio`.
const fn against(palette: Palette, dark: f64, light: f64, backdrop: Backdrop, ratio: f64) -> Spec {
    Spec {
        palette,
        dark,
        light,
        relation: Some(Relation {
            backdrop,
            second: None,
            ratio,
        }),
        pair: None,
    }
}

/// A role that contrasts with the highest surface by `ratio` and keeps its
/// distance from the other role of `pair`.
const fn paired(palette: Palette, dark: f64, light: f64, ratio: f64, pair: Pair) -> Spec {
    Spec {
        palette,
        dark,
        light,
        relation: Some(Relation {
            backdrop: Backdrop::HighestSurface,
            second: None,
            ratio,
        }),
        pair: Some(pair),
    }
}

/// A fixed-accent content role: one tone in both schemes, contrasting with
/// both fixed backgrounds.
const fn on_fixed(palette: Palette, tone: f64, dim: Role, bright: Role, ratio: f64) -> Spec {
    Spec {
        palette,
        dark: tone,
        light: tone,
        relation: Some(Relation {
            backdrop: Backdrop::Role(dim),
            second: Some(bright),
            ratio,
        }),
        pair: None,
    }
}

/// The tone rule of `role`.
#[allow(
    clippy::too_many_lines,
    reason = "one arm per role: the table is the rule set"
)]
pub(super) const fn spec(role: Role) -> Spec {
    use Palette::{Neutral, NeutralVariant};
    match role {
        Role::Background | Role::Surface => fixed(Neutral, 6.0, 98.0),
        Role::OnBackground => against(Neutral, 90.0, 10.0, Backdrop::Role(Role::Background), 3.0),
        Role::SurfaceDim => fixed(Neutral, 6.0, 87.0),
        Role::SurfaceBright => fixed(Neutral, 24.0, 98.0),
        Role::SurfaceContainerLowest => fixed(Neutral, 4.0, 100.0),
        Role::SurfaceContainerLow => fixed(Neutral, 10.0, 96.0),
        Role::SurfaceContainer => fixed(Neutral, 12.0, 94.0),
        Role::SurfaceContainerHigh => fixed(Neutral, 17.0, 92.0),
        Role::SurfaceContainerHighest => fixed(Neutral, 22.0, 90.0),
        Role::OnSurface => against(Neutral, 90.0, 10.0, Backdrop::HighestSurface, 7.0),
        Role::SurfaceVariant => fixed(NeutralVariant, 30.0, 90.0),
        Role::OnSurfaceVariant => {
            against(NeutralVariant, 80.0, 30.0, Backdrop::HighestSurface, 4.5)
        }
        Role::InverseSurface => fixed(Neutral, 90.0, 20.0),
        Role::InverseOnSurface => against(
            Neutral,
            20.0,
            95.0,
            Backdrop::Role(Role::InverseSurface),
            7.0,
        ),
        Role::Outline => against(NeutralVariant, 60.0, 50.0, Backdrop::HighestSurface, 3.0),
        Role::OutlineVariant => against(NeutralVariant, 30.0, 80.0, Backdrop::HighestSurface, 1.0),
        Role::Scrim => fixed(Neutral, 0.0, 0.0),
        Role::SurfaceTint => fixed(Palette::Primary, 80.0, 40.0),
        Role::InversePrimary => against(
            Palette::Primary,
            40.0,
            80.0,
            Backdrop::Role(Role::InverseSurface),
            4.5,
        ),
        Role::Primary => paired(
            Palette::Primary,
            80.0,
            40.0,
            4.5,
            Pair::nearer(Role::PrimaryContainer, Role::Primary),
        ),
        Role::OnPrimary => against(
            Palette::Primary,
            20.0,
            100.0,
            Backdrop::Role(Role::Primary),
            7.0,
        ),
        Role::PrimaryContainer => paired(
            Palette::Primary,
            30.0,
            90.0,
            1.0,
            Pair::nearer(Role::PrimaryContainer, Role::Primary),
        ),
        Role::OnPrimaryContainer => against(
            Palette::Primary,
            90.0,
            30.0,
            Backdrop::Role(Role::PrimaryContainer),
            4.5,
        ),
        Role::Secondary => paired(
            Palette::Secondary,
            80.0,
            40.0,
            4.5,
            Pair::nearer(Role::SecondaryContainer, Role::Secondary),
        ),
        Role::OnSecondary => against(
            Palette::Secondary,
            20.0,
            100.0,
            Backdrop::Role(Role::Secondary),
            7.0,
        ),
        Role::SecondaryContainer => paired(
            Palette::Secondary,
            30.0,
            90.0,
            1.0,
            Pair::nearer(Role::SecondaryContainer, Role::Secondary),
        ),
        Role::OnSecondaryContainer => against(
            Palette::Secondary,
            90.0,
            30.0,
            Backdrop::Role(Role::SecondaryContainer),
            4.5,
        ),
        Role::Tertiary => paired(
            Palette::Tertiary,
            80.0,
            40.0,
            4.5,
            Pair::nearer(Role::TertiaryContainer, Role::Tertiary),
        ),
        Role::OnTertiary => against(
            Palette::Tertiary,
            20.0,
            100.0,
            Backdrop::Role(Role::Tertiary),
            7.0,
        ),
        Role::TertiaryContainer => paired(
            Palette::Tertiary,
            30.0,
            90.0,
            1.0,
            Pair::nearer(Role::TertiaryContainer, Role::Tertiary),
        ),
        Role::OnTertiaryContainer => against(
            Palette::Tertiary,
            90.0,
            30.0,
            Backdrop::Role(Role::TertiaryContainer),
            4.5,
        ),
        Role::Error => paired(
            Palette::Error,
            80.0,
            40.0,
            4.5,
            Pair::nearer(Role::ErrorContainer, Role::Error),
        ),
        Role::OnError => against(
            Palette::Error,
            20.0,
            100.0,
            Backdrop::Role(Role::Error),
            7.0,
        ),
        Role::ErrorContainer => paired(
            Palette::Error,
            30.0,
            90.0,
            1.0,
            Pair::nearer(Role::ErrorContainer, Role::Error),
        ),
        Role::OnErrorContainer => against(
            Palette::Error,
            90.0,
            30.0,
            Backdrop::Role(Role::ErrorContainer),
            4.5,
        ),
        Role::PrimaryFixed => paired(
            Palette::Primary,
            90.0,
            90.0,
            1.0,
            Pair::lighter(Role::PrimaryFixed, Role::PrimaryFixedDim),
        ),
        Role::PrimaryFixedDim => paired(
            Palette::Primary,
            80.0,
            80.0,
            1.0,
            Pair::lighter(Role::PrimaryFixed, Role::PrimaryFixedDim),
        ),
        Role::OnPrimaryFixed => on_fixed(
            Palette::Primary,
            10.0,
            Role::PrimaryFixedDim,
            Role::PrimaryFixed,
            7.0,
        ),
        Role::OnPrimaryFixedVariant => on_fixed(
            Palette::Primary,
            30.0,
            Role::PrimaryFixedDim,
            Role::PrimaryFixed,
            4.5,
        ),
        Role::SecondaryFixed => paired(
            Palette::Secondary,
            90.0,
            90.0,
            1.0,
            Pair::lighter(Role::SecondaryFixed, Role::SecondaryFixedDim),
        ),
        Role::SecondaryFixedDim => paired(
            Palette::Secondary,
            80.0,
            80.0,
            1.0,
            Pair::lighter(Role::SecondaryFixed, Role::SecondaryFixedDim),
        ),
        Role::OnSecondaryFixed => on_fixed(
            Palette::Secondary,
            10.0,
            Role::SecondaryFixedDim,
            Role::SecondaryFixed,
            7.0,
        ),
        Role::OnSecondaryFixedVariant => on_fixed(
            Palette::Secondary,
            30.0,
            Role::SecondaryFixedDim,
            Role::SecondaryFixed,
            4.5,
        ),
        Role::TertiaryFixed => paired(
            Palette::Tertiary,
            90.0,
            90.0,
            1.0,
            Pair::lighter(Role::TertiaryFixed, Role::TertiaryFixedDim),
        ),
        Role::TertiaryFixedDim => paired(
            Palette::Tertiary,
            80.0,
            80.0,
            1.0,
            Pair::lighter(Role::TertiaryFixed, Role::TertiaryFixedDim),
        ),
        Role::OnTertiaryFixed => on_fixed(
            Palette::Tertiary,
            10.0,
            Role::TertiaryFixedDim,
            Role::TertiaryFixed,
            7.0,
        ),
        Role::OnTertiaryFixedVariant => on_fixed(
            Palette::Tertiary,
            30.0,
            Role::TertiaryFixedDim,
            Role::TertiaryFixed,
            4.5,
        ),
    }
}
