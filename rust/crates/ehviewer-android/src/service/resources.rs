//! String and plural resources through JNI.

use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::jint;
use jni::{Env, JValue, jni_sig, jni_str};

use super::text::{self, Argument, Name, Resources, Unit};
use crate::runtime::Error;
use ehviewer_download::notification::Text;

/// The `Resources` of the application context and its package name.
pub(super) struct Strings<'local> {
    resources: JObject<'local>,
    package: String,
}

impl<'local> Strings<'local> {
    /// The resources of `context`.
    pub(super) fn new(env: &mut Env<'local>, context: &JObject<'_>) -> Result<Self, Error> {
        let resources = env
            .call_method(
                context,
                jni_str!("getResources"),
                jni_sig!(() -> android.content.res.Resources),
                &[],
            )?
            .l()?;
        let package = env
            .call_method(
                context,
                jni_str!("getPackageName"),
                jni_sig!(() -> JString),
                &[],
            )?
            .l()?;
        let package = env.cast_local::<JString<'_>>(package)?.try_to_string(env)?;
        Ok(Self { resources, package })
    }

    /// The package name of the application.
    pub(super) fn package(&self) -> &str {
        &self.package
    }

    /// The identifier of the resource `name` of `kind` in the package
    /// `package`.
    pub(super) fn identifier(
        &self,
        env: &mut Env<'local>,
        name: &str,
        kind: &str,
        package: &str,
    ) -> Result<jint, Error> {
        let name = env.new_string(name)?;
        let kind = env.new_string(kind)?;
        let package = env.new_string(package)?;
        Ok(env
            .call_method(
                &self.resources,
                jni_str!("getIdentifier"),
                jni_sig!((name: JString, kind: JString, package: JString) -> jint),
                &[
                    JValue::Object(&name),
                    JValue::Object(&kind),
                    JValue::Object(&package),
                ],
            )?
            .i()?)
    }

    /// `text` rendered in the user's language.
    pub(super) fn render(&self, env: &mut Env<'local>, text: &Text) -> String {
        text::render(text, &mut Bound { env, strings: self })
    }

    /// `text` rendered, as a Java string.
    pub(super) fn java_text(
        &self,
        env: &mut Env<'local>,
        text: &Text,
    ) -> Result<JString<'local>, Error> {
        let rendered = self.render(env, text);
        Ok(env.new_string(rendered)?)
    }

    fn string(
        &self,
        env: &mut Env<'local>,
        name: Name,
        arguments: &[Argument<'_>],
    ) -> Result<String, Error> {
        let id = self.identifier(env, name.resource(), "string", &self.package)?;
        let values = JObjectArray::<JObject<'_>>::new(env, arguments.len(), JObject::null())?;
        for (index, argument) in arguments.iter().enumerate() {
            let value: JObject<'_> = match argument {
                Argument::Text(text) => env.new_string(text)?.into(),
                Argument::Count(count) => env
                    .call_static_method(
                        jni_str!("java/lang/Long"),
                        jni_str!("valueOf"),
                        jni_sig!((value: jlong) -> java.lang.Long),
                        &[JValue::Long(*count)],
                    )?
                    .l()?,
            };
            values.set_element(env, index, &value)?;
        }
        let string = env
            .call_method(
                &self.resources,
                jni_str!("getString"),
                jni_sig!((id: jint, arguments: java.lang.Object[]) -> JString),
                &[JValue::Int(id), JValue::Object(&values)],
            )?
            .l()?;
        Ok(env.cast_local::<JString<'_>>(string)?.try_to_string(env)?)
    }

    fn quantity(&self, env: &mut Env<'local>, unit: Unit, quantity: i32) -> Result<String, Error> {
        let id = self.identifier(env, unit.resource(), "plurals", &self.package)?;
        let string = env
            .call_method(
                &self.resources,
                jni_str!("getQuantityString"),
                jni_sig!((id: jint, quantity: jint) -> JString),
                &[JValue::Int(id), JValue::Int(quantity)],
            )?
            .l()?;
        Ok(env.cast_local::<JString<'_>>(string)?.try_to_string(env)?)
    }

    /// `String.format(Locale.getDefault(), "%.1f", value)`.
    fn decimal(env: &mut Env<'local>, value: f64) -> Result<String, Error> {
        let locale = env
            .call_static_method(
                jni_str!("java/util/Locale"),
                jni_str!("getDefault"),
                jni_sig!(() -> java.util.Locale),
                &[],
            )?
            .l()?;
        let pattern = env.new_string("%.1f")?;
        let number = env
            .call_static_method(
                jni_str!("java/lang/Double"),
                jni_str!("valueOf"),
                jni_sig!((value: jdouble) -> java.lang.Double),
                &[JValue::Double(value)],
            )?
            .l()?;
        let values = JObjectArray::<JObject<'_>>::new(env, 1, JObject::null())?;
        values.set_element(env, 0, &number)?;
        let text = env
            .call_static_method(
                jni_str!("java/lang/String"),
                jni_str!("format"),
                jni_sig!((locale: java.util.Locale, pattern: JString, values: java.lang.Object[]) -> JString),
                &[
                    JValue::Object(&locale),
                    JValue::Object(&pattern),
                    JValue::Object(&values),
                ],
            )?
            .l()?;
        Ok(env.cast_local::<JString<'_>>(text)?.try_to_string(env)?)
    }
}

/// The resources with the JNI environment they are read through. A failed
/// read is logged and shows the resource name.
struct Bound<'a, 'local> {
    env: &'a mut Env<'local>,
    strings: &'a Strings<'local>,
}

impl Resources for Bound<'_, '_> {
    fn string(&mut self, name: Name, arguments: &[Argument<'_>]) -> String {
        self.strings
            .string(self.env, name, arguments)
            .unwrap_or_else(|error| {
                log::error!("string resource {}: {error}", name.resource());
                name.resource().to_owned()
            })
    }

    fn quantity(&mut self, unit: Unit, quantity: i32) -> String {
        self.strings
            .quantity(self.env, unit, quantity)
            .unwrap_or_else(|error| {
                log::error!("plural resource {}: {error}", unit.resource());
                unit.resource().to_owned()
            })
    }

    fn decimal(&mut self, value: f64) -> String {
        Strings::decimal(self.env, value).unwrap_or_else(|error| {
            log::error!("decimal format: {error}");
            format!("{value:.1}")
        })
    }
}
