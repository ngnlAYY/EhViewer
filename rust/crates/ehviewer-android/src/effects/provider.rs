//! Files the application hands to other applications.

use jni::Env;
use jni::objects::JObject;

use super::Android;
use crate::framework::{file_provider_uri, package_name};
use crate::provider::{authority, file_of};
use crate::runtime::Error;
use crate::saf::parse;

/// The address another application can read: a `file:` address becomes the
/// content address `FileProvider.getUriForFile` gives over the provider of
/// the manifest; any other address is parsed as it is.
pub(super) fn readable<'local>(
    android: &Android,
    env: &mut Env<'local>,
    context: &JObject<'_>,
    address: &str,
) -> Result<JObject<'local>, Error> {
    let Some(path) = file_of(address) else {
        return parse(env, address);
    };
    let authority = authority(package_name(env, context)?);
    file_provider_uri(env, android.runtime, context, &authority, &path)
}
