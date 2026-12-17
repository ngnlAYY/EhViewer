//! The facts of the installed build the update decisions use.

/// The installed build.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Installed {
    /// The application id; a downloaded package must declare the same one.
    pub package: String,
    /// The version name the release channel compares with a release tag.
    pub version_name: String,
    /// The abbreviated commit the build was made from, which the CI channel
    /// compares with the latest successful build.
    pub commit_sha: String,
    /// The commit time in epoch seconds: the time of the last check until one
    /// is made.
    pub commit_time: i64,
    /// Whether the build is a snapshot, which selects the CI channel until
    /// the setting says otherwise.
    pub snapshot: bool,
    /// The build flavor a published binary's name contains.
    pub flavor: String,
    /// The ABIs the device runs, in preference order.
    pub abis: Vec<String>,
}

impl Installed {
    /// A release build of `package` at `version_name`, with no commit, no
    /// flavor and the ABI of the running library.
    #[must_use]
    pub fn new(package: impl Into<String>, version_name: impl Into<String>) -> Self {
        Self {
            package: package.into(),
            version_name: version_name.into(),
            commit_sha: String::new(),
            commit_time: 0,
            snapshot: false,
            flavor: String::new(),
            abis: abi_of(std::env::consts::ARCH)
                .map(str::to_owned)
                .into_iter()
                .collect(),
        }
    }
}

/// The ABI name of the architecture `arch` (as `std::env::consts::ARCH`
/// names it), when it is one a binary is built for.
fn abi_of(arch: &str) -> Option<&'static str> {
    match arch {
        "aarch64" => Some("arm64-v8a"),
        "x86_64" => Some("x86_64"),
        "arm" => Some("armeabi-v7a"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
