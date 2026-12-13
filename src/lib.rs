// Shared GameMaker sprite core: Android JNI and iOS C ABI.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use std::ffi::{CStr, CString, c_char};
use std::path::Component;
use std::sync::{Mutex, OnceLock};

#[cfg(target_os = "android")]
use std::ffi::c_void;

#[cfg(target_os = "android")]
use jni::{
    JNIEnv, JavaVM, NativeMethod,
    objects::{JClass, JObject, JString, JValue},
    sys::{JNI_ERR, JNI_VERSION_1_6, jdouble, jint, jstring},
};

const SPECS_PATH: &str = "sprite-specs.tsv";
const STRIP_DIR: &str = "sprite_strips";
const FRAME_DIR: &str = "sprite_frames";
const MAX_DIMENSION: u32 = 16384;
const MAX_PIXELS: u64 = 16_777_216;
const MAX_FRAME_DIMENSION: u32 = 4096;

#[derive(Clone, Copy, Debug)]
struct Spec {
    frames: i32,
    origin_x: i32,
    origin_y: i32,
    playback_speed: f64,
    playback_type: i32,
    split_frames: bool,
}

static SPECS: OnceLock<Mutex<Option<Vec<(i32, Spec)>>>> = OnceLock::new();
static ROOTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

static SPRITE_ASSET_BASE: Mutex<i32> = Mutex::new(0);

fn specs_guard() -> &'static Mutex<Option<Vec<(i32, Spec)>>> {
    SPECS.get_or_init(|| Mutex::new(None))
}

fn roots() -> Vec<PathBuf> {
    ROOTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_reset() {
    *specs_guard().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn set_roots(new: Vec<PathBuf>) {
    let mut current = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
    if *current != new {
        *current = new;
        drop(current);
        tvo_sprite_direct_reset();
    }
}

/// # Safety
/// Both pointers must be valid NUL-terminated UTF-8 strings during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tvo_sprite_direct_configure(
    documents: *const c_char,
    bundle: *const c_char,
) -> i32 {
    if documents.is_null() || bundle.is_null() {
        return 0;
    }
    let (Ok(doc), Ok(app)) = (
        unsafe { CStr::from_ptr(documents) }.to_str(),
        unsafe { CStr::from_ptr(bundle) }.to_str(),
    ) else {
        return 0;
    };
    if !Path::new(doc).is_absolute() || !Path::new(app).is_absolute() {
        return 0;
    }
    set_roots(vec![doc.into(), Path::new(app).join("games"), app.into()]);
    1
}

fn resolve(roots: &[PathBuf], name: &Path) -> Option<PathBuf> {
    if name
        .components()
        .any(|p| !matches!(p, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    for root in roots {
        let path = root.join(name);
        if path.is_file() {
            return Some(path);
        }
        if let Ok(tail) = name.strip_prefix("TVODroid_Res") {
            let alt = root.join("tvodroid_res").join(tail);
            if alt.is_file() {
                return Some(alt);
            }
        }
    }
    None
}

fn external_resource_path(relative: &str) -> Option<PathBuf> {
    resolve(&roots(), Path::new(&relative.replace('\\', "/")))
}

/// # Safety
/// Input must be null or a live NUL-terminated UTF-8 string. Free non-null
/// results exactly once with tvo_sprite_direct_free_path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tvo_sprite_direct_audio_path(name: *const c_char) -> *mut c_char {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { CStr::from_ptr(name) }
        .to_str()
        .ok()
        .and_then(external_resource_path)
        .and_then(|path| CString::new(path.to_str()?).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// Only pass null or an unmodified owned result from tvo_sprite_direct_audio_path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tvo_sprite_direct_free_path(path: *mut c_char) {
    if !path.is_null() {
        drop(unsafe { CString::from_raw(path) });
    }
}

fn is_safe_png(path: &Path, max_dimension: u32, max_pixels: u64) -> bool {
    let mut header = [0u8; 26];
    if fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .is_err()
        || &header[..8] != b"\x89PNG\r\n\x1a\n"
        || &header[12..16] != b"IHDR"
    {
        return false;
    }
    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    if width < 1 || height < 1 || width > max_dimension || height > max_dimension {
        return false;
    }
    // Only normalized 8-bit RGBA (PNG color type 6) is accepted, matching the
    // original C# plugin's safety check for the GameMaker runner.
    if header[24] != 8 || header[25] != 6 {
        return false;
    }
    (width as u64) * (height as u64) <= max_pixels
}

fn load_specs(roots: &[PathBuf]) -> Vec<(i32, Spec)> {
    let mut loaded = Vec::new();
    let Some(path) = resolve(roots, Path::new(SPECS_PATH)) else {
        return loaded;
    };
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            return loaded;
        }
    };
    let mut lines = text.lines();
    if lines.next().is_none() {
        return loaded;
    }
    // Standalone packs place both media directories beside the metadata.
    let media = if roots.len() == 1
        && (roots[0].join(STRIP_DIR).is_dir() || roots[0].join(FRAME_DIR).is_dir())
    {
        Path::new("")
    } else {
        Path::new("TVODroid_Res")
    };
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 7 {
            continue;
        }
        let index: i32 = match fields[0].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        if index < 0 || fields[1].starts_with("_filter_") {
            continue;
        }
        let frames: i32 = match fields[2].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        if frames < 1 {
            continue;
        }
        let origin_x: i32 = match fields[3].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let origin_y: i32 = match fields[4].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let playback_speed: f64 = match fields[5].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        if !playback_speed.is_finite() {
            continue;
        }
        let playback_type: i32 = match fields[6].trim().parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let strip_path = media.join(STRIP_DIR).join(format!("{}.png", index));
        let split_frames = !resolve(roots, &strip_path)
            .is_some_and(|p| is_safe_png(&p, MAX_DIMENSION, MAX_PIXELS));
        if split_frames {
            let first_frame = media.join(FRAME_DIR).join(index.to_string()).join("0.png");
            if !resolve(roots, &first_frame)
                .is_some_and(|p| is_safe_png(&p, MAX_FRAME_DIMENSION, MAX_PIXELS))
            {
                continue;
            }
        }
        let spec = Spec {
            frames,
            origin_x,
            origin_y,
            playback_speed,
            playback_type,
            split_frames,
        };
        match loaded.iter_mut().find(|(i, _)| *i == index) {
            Some(entry) => entry.1 = spec,
            None => loaded.push((index, spec)),
        }
    }
    loaded.sort_unstable_by_key(|(index, _)| *index);
    loaded
}

fn with_specs<R>(callback: impl FnOnce(&[(i32, Spec)]) -> R) -> R {
    let mut slot = specs_guard().lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        *slot = Some(load_specs(&roots()));
    }
    callback(slot.as_deref().unwrap())
}

fn index(asset: f64) -> i32 {
    let base = *SPRITE_ASSET_BASE.lock().unwrap_or_else(|e| e.into_inner());
    let rounded = asset.round();
    if !(i32::MIN as f64..=i32::MAX as f64).contains(&rounded) {
        return i32::MIN;
    }
    (rounded as i32).checked_sub(base).unwrap_or(i32::MIN)
}

fn get_spec(asset: f64) -> Option<Spec> {
    let idx = index(asset);
    with_specs(|specs| {
        specs
            .binary_search_by_key(&idx, |(index, _)| *index)
            .ok()
            .map(|position| specs[position].1)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_set_base(sprite_zero: f64) -> f64 {
    let mut base = SPRITE_ASSET_BASE.lock().unwrap_or_else(|e| e.into_inner());
    let rounded = sprite_zero.round();
    if (i32::MIN as f64..=i32::MAX as f64).contains(&rounded) {
        *base = rounded as i32;
    }
    *base as f64
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_probe() -> f64 {
    with_specs(|specs| specs.len() as f64)
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_valid(asset: f64) -> f64 {
    let idx = index(asset);
    let valid = with_specs(|specs| {
        specs
            .binary_search_by_key(&idx, |(index, _)| *index)
            .is_ok()
    });
    if valid { 1.0 } else { 0.0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_index(asset: f64) -> f64 {
    index(asset) as f64
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_frames(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) => spec.frames as f64,
        None => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_origin_x(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) => spec.origin_x as f64,
        None => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_origin_y(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) => spec.origin_y as f64,
        None => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_speed(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) => spec.playback_speed,
        None => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_speed_type(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) => spec.playback_type as f64,
        None => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_split(asset: f64) -> f64 {
    match get_spec(asset) {
        Some(spec) if spec.split_frames => 1.0,
        _ => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tvo_sprite_direct_count() -> f64 {
    with_specs(|specs| specs.len() as f64)
}

// Android GameMaker extensions call public Java methods. The Java proxy records
// its generated package-qualified class name before loading this library, so
// JNI_OnLoad can bind these callbacks without hard-coding the game's package.
#[cfg(target_os = "android")]
const JNI_BRIDGE_CLASS_PROPERTY: &str = "com.tvodroid.sprite.direct.jni_class";

#[cfg(target_os = "android")]
fn ensure_android_resource_root(env: &mut JNIEnv<'_>) -> Result<(), String> {
    if !roots().is_empty() {
        return Ok(());
    }

    let result = (|| -> Result<(), String> {
        let context = env
            .call_static_method(
                "com/yoyogames/runner/RunnerJNILib",
                "GetApplicationContext",
                "()Landroid/content/Context;",
                &[],
            )
            .map_err(|error| error.to_string())?
            .l()
            .map_err(|error| error.to_string())?;
        if context.is_null() {
            return Err("RunnerJNILib.GetApplicationContext returned null".to_string());
        }

        let null_argument = JObject::null();
        let directory = env
            .call_method(
                &context,
                "getExternalFilesDir",
                "(Ljava/lang/String;)Ljava/io/File;",
                &[JValue::Object(&null_argument)],
            )
            .map_err(|error| error.to_string())?
            .l()
            .map_err(|error| error.to_string())?;
        if directory.is_null() {
            return Err("Context.getExternalFilesDir returned null".to_string());
        }

        let path = env
            .call_method(&directory, "getAbsolutePath", "()Ljava/lang/String;", &[])
            .map_err(|error| error.to_string())?
            .l()
            .map_err(|error| error.to_string())?;
        if path.is_null() {
            return Err("External files directory path is null".to_string());
        }

        let path = env
            .get_string(&JString::from(path))
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .into_owned();
        if path.is_empty() {
            return Err("External files directory path is empty".to_string());
        }

        set_roots(vec![PathBuf::from(path)]);
        Ok(())
    })();

    if result.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }

    result
}

#[cfg(target_os = "android")]
fn prepare_android_resource_root(env: &mut JNIEnv<'_>) {
    let _ = ensure_android_resource_root(env);
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_set_base(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    sprite_zero: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_set_base(sprite_zero)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_probe(mut env: JNIEnv<'_>, _class: JClass<'_>) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_probe()
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_valid(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_valid(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_index(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_index(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_frames(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_frames(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_origin_x(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_origin_x(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_origin_y(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_origin_y(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_speed(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_speed(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_speed_type(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_speed_type(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_split(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    asset: jdouble,
) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_split(asset)
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_count(mut env: JNIEnv<'_>, _class: JClass<'_>) -> jdouble {
    prepare_android_resource_root(&mut env);
    tvo_sprite_direct_count()
}

#[cfg(target_os = "android")]
unsafe extern "system" fn jni_audio_path(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    relative_path: JString<'_>,
) -> jstring {
    prepare_android_resource_root(&mut env);

    let relative_path = match env.get_string(&relative_path) {
        Ok(value) => value.to_string_lossy().into_owned(),
        Err(_) => return std::ptr::null_mut(),
    };
    let path = external_resource_path(&relative_path)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();

    match env.new_string(path) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(target_os = "android")]
fn native_method(name: &str, signature: &str, function: *mut c_void) -> NativeMethod {
    NativeMethod {
        name: name.into(),
        sig: signature.into(),
        fn_ptr: function,
    }
}

#[cfg(target_os = "android")]
fn register_game_maker_natives(env: &mut JNIEnv<'_>) -> Result<(), String> {
    let property = env
        .new_string(JNI_BRIDGE_CLASS_PROPERTY)
        .map_err(|error| error.to_string())?;
    let property = JObject::from(property);
    let class_name = env
        .call_static_method(
            "java/lang/System",
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&property)],
        )
        .map_err(|error| error.to_string())?
        .l()
        .map_err(|error| error.to_string())?;
    if class_name.is_null() {
        return Err(format!(
            "missing Java system property {JNI_BRIDGE_CLASS_PROPERTY}"
        ));
    }

    let class_name = env
        .get_string(&JString::from(class_name))
        .map_err(|error| error.to_string())?
        .to_string_lossy()
        .into_owned()
        .replace('.', "/");
    let bridge_class = env
        .find_class(class_name)
        .map_err(|error| error.to_string())?;
    let methods = [
        native_method("nativeSetBase", "(D)D", jni_set_base as *mut c_void),
        native_method("nativeProbe", "()D", jni_probe as *mut c_void),
        native_method("nativeValid", "(D)D", jni_valid as *mut c_void),
        native_method("nativeIndex", "(D)D", jni_index as *mut c_void),
        native_method("nativeFrames", "(D)D", jni_frames as *mut c_void),
        native_method("nativeOriginX", "(D)D", jni_origin_x as *mut c_void),
        native_method("nativeOriginY", "(D)D", jni_origin_y as *mut c_void),
        native_method("nativeSpeed", "(D)D", jni_speed as *mut c_void),
        native_method("nativeSpeedType", "(D)D", jni_speed_type as *mut c_void),
        native_method("nativeSplit", "(D)D", jni_split as *mut c_void),
        native_method("nativeCount", "()D", jni_count as *mut c_void),
        native_method(
            "nativeAudioPath",
            "(Ljava/lang/String;)Ljava/lang/String;",
            jni_audio_path as *mut c_void,
        ),
    ];
    env.register_native_methods(bridge_class, &methods)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn JNI_OnLoad(vm: JavaVM, _reserved: *mut c_void) -> jint {
    let mut env = match vm.get_env() {
        Ok(env) => env,
        Err(_) => return JNI_ERR,
    };
    match register_game_maker_natives(&mut env) {
        Ok(()) => JNI_VERSION_1_6,
        Err(_) => JNI_ERR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_png(path: &Path, width: u32, height: u32, bit_depth: u8, color_type: u8) {
        let mut header = [0u8; 26];
        header[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        header[12..16].copy_from_slice(b"IHDR");
        header[16..20].copy_from_slice(&width.to_be_bytes());
        header[20..24].copy_from_slice(&height.to_be_bytes());
        header[24] = bit_depth;
        header[25] = color_type;
        let mut f = fs::File::create(path).unwrap();
        f.write_all(&header).unwrap();
    }

    #[test]
    fn png_check_accepts_only_rgba_8bit() {
        let dir = std::env::temp_dir().join("tvosprite_test_png");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let ok = dir.join("ok.png");
        write_png(&ok, 32, 32, 8, 6);
        assert!(is_safe_png(&ok, 16384, 16_777_216));

        let bad_color = dir.join("bad_color.png");
        write_png(&bad_color, 32, 32, 8, 2);
        assert!(!is_safe_png(&bad_color, 16384, 16_777_216));

        let bad_depth = dir.join("bad_depth.png");
        write_png(&bad_depth, 32, 32, 4, 6);
        assert!(!is_safe_png(&bad_depth, 16384, 16_777_216));

        let too_big = dir.join("too_big.png");
        write_png(&too_big, 5000, 5000, 8, 6);
        assert!(!is_safe_png(&too_big, 16384, 16_777_216));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn specs_parse_matches_csharp_semantics() {
        let dir = std::env::temp_dir().join("tvosprite_test_specs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let res = dir.join("TVODroid_Res");
        fs::create_dir_all(res.join("sprite_strips")).unwrap();
        fs::create_dir_all(res.join("sprite_frames/1001")).unwrap();
        fs::create_dir_all(res.join("sprite_frames/1002")).unwrap();
        fs::create_dir_all(res.join("sprite_frames/1003")).unwrap();

        // Valid strip PNG (split_frames=false).
        write_png(&res.join("sprite_strips/1000.png"), 64, 64, 8, 6);
        // Strip unsafe -> falls back to frames/1001/0.png.
        write_png(&res.join("sprite_strips/1001.png"), 64, 64, 4, 6);
        write_png(&res.join("sprite_frames/1001/0.png"), 32, 32, 8, 6);
        // Strip missing -> frames/1002/0.png exists.
        write_png(&res.join("sprite_frames/1002/0.png"), 16, 16, 8, 6);
        // _filter_ row skipped entirely.
        // Bad frames row skipped (frames < 1).

        let tsv = dir.join("sprite-specs.tsv");
        fs::write(
            &tsv,
            "index\tname\tframes\tox\toy\tspeed\ttype\n\
             1000\tplayer\t4\t0\t0\t30\t0\n\
             1001\tframe_split\t2\t1\t2\t15.5\t1\n\
             1002\tframe_only\t3\t3\t4\t20\t0\n\
             _filter_1\tignored\t9\t9\t9\t9\t9\n\
             1003\tbad_frames\t0\t1\t1\t1\t1\n",
        )
        .unwrap();

        let loaded = load_specs(std::slice::from_ref(&dir));

        assert_eq!(loaded.len(), 3);

        let s0 = loaded.iter().find(|(i, _)| *i == 1000).unwrap().1;
        assert_eq!(s0.frames, 4);
        assert_eq!(s0.origin_x, 0);
        assert_eq!(s0.origin_y, 0);
        assert_eq!(s0.playback_speed, 30.0);
        assert_eq!(s0.playback_type, 0);
        assert!(!s0.split_frames);

        let s1 = loaded.iter().find(|(i, _)| *i == 1001).unwrap().1;
        assert_eq!(s1.frames, 2);
        assert_eq!(s1.origin_x, 1);
        assert_eq!(s1.origin_y, 2);
        assert_eq!(s1.playback_speed, 15.5);
        assert_eq!(s1.playback_type, 1);
        assert!(s1.split_frames);

        let s2 = loaded.iter().find(|(i, _)| *i == 1002).unwrap().1;
        assert_eq!(s2.frames, 3);
        assert!(s2.split_frames);

        assert!(loaded.iter().all(|(i, _)| *i != 1003));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exported_value_semantics_match() {
        let dir = std::env::temp_dir().join("tvosprite_test_api");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("TVODroid_Res/sprite_strips")).unwrap();
        write_png(&dir.join("TVODroid_Res/sprite_strips/7.png"), 16, 16, 8, 6);
        fs::write(
            dir.join("sprite-specs.tsv"),
            "index\tname\tframes\tox\toy\tspeed\ttype\n7\tseven\t2\t3\t4\t12\t0\n",
        )
        .unwrap();

        set_roots(vec![dir.clone()]);

        assert_eq!(tvo_sprite_direct_set_base(0.0), 0.0);
        assert_eq!(tvo_sprite_direct_probe(), 1.0);
        assert_eq!(tvo_sprite_direct_valid(7.0), 1.0);
        assert_eq!(tvo_sprite_direct_valid(8.0), 0.0);
        assert_eq!(tvo_sprite_direct_index(7.0), 7.0);
        assert_eq!(tvo_sprite_direct_frames(7.0), 2.0);
        assert_eq!(tvo_sprite_direct_origin_x(7.0), 3.0);
        assert_eq!(tvo_sprite_direct_origin_y(7.0), 4.0);
        assert_eq!(tvo_sprite_direct_speed(7.0), 12.0);
        assert_eq!(tvo_sprite_direct_speed_type(7.0), 0.0);
        assert_eq!(tvo_sprite_direct_split(7.0), 0.0);
        assert_eq!(tvo_sprite_direct_count(), 1.0);

        assert_eq!(tvo_sprite_direct_set_base(100.0), 100.0);
        assert_eq!(tvo_sprite_direct_index(107.0), 7.0);
        assert_eq!(tvo_sprite_direct_frames(107.0), 2.0);
        assert_eq!(tvo_sprite_direct_valid(100.0), 0.0);

        let docs = dir.join("Documents");
        let app = dir.join("app");
        fs::create_dir_all(app.join("games")).unwrap();
        fs::create_dir_all(&docs).unwrap();
        fs::rename(
            dir.join("sprite-specs.tsv"),
            app.join("games/sprite-specs.tsv"),
        )
        .unwrap();
        fs::rename(dir.join("TVODroid_Res"), docs.join("tvodroid_res")).unwrap();
        let doc = CString::new(docs.to_str().unwrap()).unwrap();
        let bundle = CString::new(app.to_str().unwrap()).unwrap();
        unsafe {
            assert_eq!(
                tvo_sprite_direct_configure(doc.as_ptr(), bundle.as_ptr()),
                1
            );
            assert_eq!(tvo_sprite_direct_frames(107.0), 2.0);
            assert!(
                tvo_sprite_direct_audio_path(c"../app/games/sprite-specs.tsv".as_ptr()).is_null()
            );
            let path = tvo_sprite_direct_audio_path(c"TVODroid_Res/sprite_strips/7.png".as_ptr());
            assert!(!path.is_null());
            assert_eq!(
                fs::canonicalize(CStr::from_ptr(path).to_str().unwrap()).unwrap(),
                docs.join("tvodroid_res/sprite_strips/7.png")
                    .canonicalize()
                    .unwrap()
            );
            tvo_sprite_direct_free_path(path);
        }
        fs::write(docs.join("sprite-specs.tsv"), "header\n").unwrap();
        tvo_sprite_direct_reset();
        assert_eq!(tvo_sprite_direct_count(), 0.0);
        let _ = fs::remove_dir_all(&dir);
    }
}
