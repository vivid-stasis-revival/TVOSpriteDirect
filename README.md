# tvo_sprite_direct Android/GameMaker bridge

The Rust crate continues to export the existing C ABI for desktop tooling. On
Android, `JNI_OnLoad` dynamically binds the native callbacks to
`game_maker_android_source/TVOSpriteDirect.java`; the bridge therefore works with
GameMaker's generated Android package name.

## Build

```powershell
cargo build --release --target aarch64-linux-android
```

The native library is written to:

```text
target/aarch64-linux-android/release/libTVOSpriteDirect.so
```

## GameMaker extension setup

1. Use GameMaker's **Add Source** command to select the
   `game_maker_android_source` folder, then set the Android extension class name
   to `tvo_sprite_direct`.
2. Package `libTVOSpriteDirect.so` as
   `src/main/jniLibs/arm64-v8a/libTVOSpriteDirect.so` through the extension's
   Android `ProjectFiles` folder.
3. Define the Android extension functions using the public Java method names
   shown below. Real-valued arguments and returns are `double`.

| GameMaker external name | Java method | Signature |
| --- | --- | --- |
| `tvo_sprite_direct_set_base` | `tvo_sprite_direct_set_base` | `(double) -> double` |
| `tvo_sprite_direct_probe` | `tvo_sprite_direct_probe` | `() -> double` |
| `tvo_sprite_direct_valid` | `tvo_sprite_direct_valid` | `(double) -> double` |
| `tvo_sprite_direct_index` | `tvo_sprite_direct_index` | `(double) -> double` |
| `tvo_sprite_direct_frames` | `tvo_sprite_direct_frames` | `(double) -> double` |
| `tvo_sprite_direct_origin_x` | `tvo_sprite_direct_origin_x` | `(double) -> double` |
| `tvo_sprite_direct_origin_y` | `tvo_sprite_direct_origin_y` | `(double) -> double` |
| `tvo_sprite_direct_speed` | `tvo_sprite_direct_speed` | `(double) -> double` |
| `tvo_sprite_direct_speed_type` | `tvo_sprite_direct_speed_type` | `(double) -> double` |
| `tvo_sprite_direct_split` | `tvo_sprite_direct_split` | `(double) -> double` |
| `tvo_sprite_direct_count` | `tvo_sprite_direct_count` | `() -> double` |
