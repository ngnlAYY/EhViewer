//! The startup values the tests of this crate and of its callers begin from.

use crate::shell::{Config, Platform};

/// A device that has every platform feature.
pub const PLATFORM: Platform = Platform {
    at_least_r: true,
    at_least_q: true,
    at_least_s: true,
};

/// A signed-in start of the first page with a network and no prompt pending.
pub const CONFIG: Config = Config {
    need_sign_in: false,
    launch_page: 0,
    has_network: true,
    benchmark: false,
    authentication_supported: false,
    app_link_verify_tip_shown: true,
    metered_warning: false,
    platform: PLATFORM,
};
