//! Exact comparisons: the values are generated constants.
#![allow(clippy::float_cmp)]

use super::{Corner, Corners, Role, Shape, Shapes, Size};

#[test]
fn roles_follow_the_constructor_order() {
    assert_eq!(Role::ALL.len(), 8);
    for (index, role) in Role::ALL.into_iter().enumerate() {
        assert_eq!(role as usize, index);
    }
    assert_eq!(Role::ALL[0].name(), "extraSmall");
    assert_eq!(Role::ALL[4].name(), "extraLarge");
    assert_eq!(Role::ALL[7].name(), "extraExtraLarge");
    let mut names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Role::ALL.len());
}

#[test]
fn default_radii_in_dp() {
    let shapes = Shapes::default();
    let expected = [4.0, 8.0, 12.0, 16.0, 28.0, 20.0, 32.0, 48.0];
    for (role, dp) in Role::ALL.into_iter().zip(expected) {
        assert!((shapes[role] - dp).abs() < f32::EPSILON, "{}", role.name());
    }
}

#[test]
fn every_role_is_a_uniform_corner_token() {
    let shapes = Shapes::default();
    for role in Role::ALL {
        assert_eq!(
            role.corner().shape(),
            Shape::Uniform(shapes[role]),
            "{}",
            role.name()
        );
    }
}

#[test]
fn corner_tokens_cover_every_shape_kind() {
    assert_eq!(Corner::ALL.len(), 15);
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        assert_eq!(corner as usize, index);
        assert!(corner.name().starts_with("Corner"));
    }
    assert_eq!(Corner::None.shape(), Shape::None);
    assert_eq!(Corner::Full.shape(), Shape::Full);
    assert_eq!(Corner::ExtraExtraLarge.shape(), Shape::Uniform(48.0));
    let top = Corners {
        top_start: 16.0,
        top_end: 16.0,
        bottom_end: 0.0,
        bottom_start: 0.0,
    };
    assert_eq!(Corner::LargeTop.shape(), Shape::Corners(top));
    let end = Corners {
        top_start: 0.0,
        top_end: 16.0,
        bottom_end: 16.0,
        bottom_start: 0.0,
    };
    assert_eq!(Corner::LargeEnd.shape(), Shape::Corners(end));
}

#[test]
fn radii_resolve_every_shape_but_full() {
    let uniform = Shape::Uniform(12.0).radii().unwrap();
    assert_eq!(uniform.top_start, 12.0);
    assert_eq!(uniform.bottom_start, 12.0);
    assert_eq!(Shape::None.radii().unwrap().top_end, 0.0);
    assert_eq!(Shape::Full.radii(), None);
    let corners = Corner::ExtraSmallTop.shape().radii().unwrap();
    assert_eq!((corners.top_end, corners.bottom_end), (4.0, 0.0));
}

#[test]
fn corner_sizes_in_dp() {
    assert_eq!(Size::ALL.len(), 9);
    for (index, size) in Size::ALL.into_iter().enumerate() {
        assert_eq!(size as usize, index);
        assert!(size.name().starts_with("CornerValue"));
    }
    assert_eq!(Size::None.dp(), 0.0);
    assert_eq!(Size::ExtraSmall.dp(), 4.0);
    assert_eq!(Size::LargeIncreased.dp(), 20.0);
    assert_eq!(Size::ExtraExtraLarge.dp(), 48.0);
}
