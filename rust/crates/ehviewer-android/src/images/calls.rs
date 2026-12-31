//! `android.graphics.ImageDecoder` through JNI.

use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use ehviewer_reader::picture::Size;

use super::{Bitmap, BitmapDecoder, Failure};
use crate::framework::after;
use crate::runtime::{Error, Runtime};

/// The thin Java class of the APK that sets the target of one decode.
const TARGET: &jni::strings::JNIStr = jni_str!("moe.tarsin.ehviewer.rust.ImageTarget");

const OUT_OF_MEMORY: &str = "java.lang.OutOfMemoryError";

/// `ImageDecoder.decodeBitmap` with a software `ARGB_8888` bitmap, reached
/// from any thread.
#[derive(Clone, Copy, Debug)]
pub struct ImageDecoderCalls {
    runtime: &'static Runtime,
}

impl ImageDecoderCalls {
    /// The decoder of the installed runtime.
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }
}

impl BitmapDecoder for ImageDecoderCalls {
    fn decode(&self, source: &[u8], target_edge: u32) -> Result<Bitmap, Failure> {
        self.runtime
            .with_env(|env, _| decode(env, self.runtime, source, target_edge))
            .map_err(|error: Error| {
                if error.exception() == Some(OUT_OF_MEMORY) {
                    Failure::OutOfMemory
                } else {
                    Failure::Corrupt(error.to_string())
                }
            })?
            .ok_or(Failure::OutOfMemory)
    }
}

/// Decodes `source` and copies the pixels; the bitmap is recycled also when the
/// copy fails. `None` when there is no memory for the pixels.
fn decode(
    env: &mut Env<'_>,
    runtime: &Runtime,
    source: &[u8],
    target_edge: u32,
) -> Result<Option<Bitmap>, Error> {
    let (bitmap, size) = decode_bitmap(env, runtime, source, target_edge)?;
    let pixels = argb_pixels(env, &bitmap, size);
    after(env, pixels, |env| recycle(env, &bitmap))
}

fn recycle(env: &mut Env<'_>, bitmap: &JObject<'_>) -> Result<(), Error> {
    env.call_method(bitmap, jni_str!("recycle"), jni_sig!(() -> void), &[])?;
    Ok(())
}

/// `ImageDecoder.decodeBitmap` of `source`; `ImageTarget` asks for the
/// software allocator, an immutable premultiplied sRGB bitmap and the sample
/// size of `target_edge`. Returns the bitmap and the size of the image in
/// `source`, which `ImageTarget` notes.
fn decode_bitmap<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    source: &[u8],
    target_edge: u32,
) -> Result<(JObject<'local>, Size), Error> {
    // The file is not copied to the Java heap.
    // SAFETY: the buffer covers exactly `source`, which is borrowed for this
    // whole function. Java only reads it, and only until `decodeBitmap`
    // returns below: the bitmap holds its own pixels, and neither the buffer
    // nor its `ImageDecoder.Source` is used afterwards.
    #[allow(unsafe_code, reason = "lends Rust memory to Java as a direct buffer")]
    let buffer = unsafe { env.new_direct_byte_buffer(source.as_ptr().cast_mut(), source.len()) }?;
    let image_source = env
        .call_static_method(
            jni_str!("android/graphics/ImageDecoder"),
            jni_str!("createSource"),
            jni_sig!((byte_buffer: java.nio.ByteBuffer) -> android.graphics.ImageDecoder::Source),
            &[JValue::Object(&buffer)],
        )?
        .l()?;
    let class = runtime.load_class(env, TARGET)?;
    let edge = i32::try_from(target_edge).unwrap_or(i32::MAX);
    let listener = env.new_object(&class, jni_sig!((edge: jint) -> void), &[JValue::Int(edge)])?;
    let bitmap = env
        .call_static_method(
            jni_str!("android/graphics/ImageDecoder"),
            jni_str!("decodeBitmap"),
            jni_sig!((source: android.graphics.ImageDecoder::Source, on_header_decoded_listener: android.graphics.ImageDecoder::OnHeaderDecodedListener) -> android.graphics.Bitmap),
            &[JValue::Object(&image_source), JValue::Object(&listener)],
        )?
        .l()?;
    let width = env
        .get_field(&listener, jni_str!("width"), jni_sig!(jint))?
        .i()?;
    let height = env
        .get_field(&listener, jni_str!("height"), jni_sig!(jint))?
        .i()?;
    let size = Size {
        width: u32::try_from(width).unwrap_or(0),
        height: u32::try_from(height).unwrap_or(0),
    };
    Ok((bitmap, size))
}

fn argb_pixels(
    env: &mut Env<'_>,
    bitmap: &JObject<'_>,
    source: Size,
) -> Result<Option<Bitmap>, Error> {
    let config = env
        .call_method(
            bitmap,
            jni_str!("getConfig"),
            jni_sig!(() -> android.graphics.Bitmap::Config),
            &[],
        )?
        .l()?;
    let name = env
        .call_method(&config, jni_str!("name"), jni_sig!(() -> JString), &[])?
        .l()?;
    let name = env.cast_local::<JString<'_>>(name)?.try_to_string(env)?;
    if name == "ARGB_8888" {
        return copy_pixels(env, bitmap, source);
    }
    let argb = env.new_string("ARGB_8888")?;
    let target = env
        .call_static_method(
            jni_str!("android/graphics/Bitmap$Config"),
            jni_str!("valueOf"),
            jni_sig!((text: JString) -> android.graphics.Bitmap::Config),
            &[JValue::Object(&argb)],
        )?
        .l()?;
    let converted = env
        .call_method(
            bitmap,
            jni_str!("copy"),
            jni_sig!((config: android.graphics.Bitmap::Config, value: boolean) -> android.graphics.Bitmap),
            &[JValue::Object(&target), JValue::Bool(false)],
        )?
        .l()?;
    let pixels = copy_pixels(env, &converted, source);
    after(env, pixels, |env| recycle(env, &converted))
}

fn copy_pixels(
    env: &mut Env<'_>,
    bitmap: &JObject<'_>,
    source: Size,
) -> Result<Option<Bitmap>, Error> {
    let width = env
        .call_method(bitmap, jni_str!("getWidth"), jni_sig!(() -> jint), &[])?
        .i()?;
    let height = env
        .call_method(bitmap, jni_str!("getHeight"), jni_sig!(() -> jint), &[])?
        .i()?;
    let (width, height) = (
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    let length = width as usize * height as usize * 4;
    let mut rgba = Vec::new();
    if rgba.try_reserve_exact(length).is_err() {
        return Ok(None);
    }
    rgba.resize(length, 0);
    // SAFETY: the buffer covers exactly the `length` initialised bytes of
    // `rgba`, which is neither moved nor touched while Java can write:
    // `copyPixelsToBuffer` fills it before it returns, keeps no reference, and
    // the buffer is not used afterwards.
    #[allow(unsafe_code, reason = "lends Rust memory to Java as a direct buffer")]
    let buffer = unsafe { env.new_direct_byte_buffer(rgba.as_mut_ptr(), length) }?;
    env.call_method(
        bitmap,
        jni_str!("copyPixelsToBuffer"),
        jni_sig!((buffer: java.nio.Buffer) -> void),
        &[JValue::Object(&buffer)],
    )?;
    Ok(Some(Bitmap {
        width,
        height,
        source,
        rgba,
    }))
}
