//! The build the application was made from: its commit and its channel.

/// The commit and the channel of the running build.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Build {
    /// The abbreviated commit (seven or more hexadecimal digits); empty when
    /// the build names none.
    pub commit_sha: &'static str,
    /// The commit time in epoch seconds; 0 when the build names none.
    pub commit_time: i64,
    /// Whether the build is a snapshot, as opposed to a release.
    pub snapshot: bool,
}

impl Build {
    /// The build from the text the build script embedded: a commit that is
    /// not seven or more hexadecimal digits is none, and a time that is not a
    /// number is 0.
    #[must_use]
    pub fn parse(commit_sha: &'static str, commit_time: &str, release: bool) -> Self {
        let valid =
            commit_sha.len() >= 7 && commit_sha.bytes().all(|byte| byte.is_ascii_hexdigit());
        Self {
            commit_sha: if valid { commit_sha } else { "" },
            commit_time: commit_time.trim().parse().unwrap_or(0),
            snapshot: !release,
        }
    }

    /// The build of the running application: its commit as embedded at build
    /// time, and a snapshot unless `EHVIEWER_RELEASE` was set then.
    #[must_use]
    pub fn current() -> Self {
        Self::parse(
            option_env!("EHVIEWER_COMMIT_SHA").unwrap_or_default(),
            option_env!("EHVIEWER_COMMIT_TIME").unwrap_or_default(),
            option_env!("EHVIEWER_RELEASE").is_some(),
        )
    }
}

#[cfg(test)]
mod tests;
