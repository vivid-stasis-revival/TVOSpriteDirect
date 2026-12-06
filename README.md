# DirectSprite

YES THIS IS FINAL STREAMING ASSETS SOLUTION。

这是给 GameMaker 这坨史一样的引擎做的 Sprite 直读扩展

## Plaudite 修复补丁(UTMT/UndertaleModCli)
`mods_patches/csx_style_patches/plaudite_patch/apply_plaudite.csx` <- 就这个文件

哦对了打包剧情图片得按 `mods_patches/plaudite_patch/README.md` 把 PNG 和索引合进去

PNG 就是 Plaudite 的剧情 CG 帧加那张噪声纹理页（22 张子帧 + 1 张噪声页），`mods_patches/csx_style_patches/plaudite_patch/android/frames.csx` 从本地资源导出

索引： `tvo_locale` 里面的 catalog.sqlite，存媒体键到 PNG 的对应。（如果给Android用的话）两样最后都塞进 APK 的 `assets/tvo_locale`


## 在 GameMaker 里用 DirectSprite

用 UTMT 打开 GameMaker 2.3+ 的字节码数据文件（Windows 一般是 `data.win`，Android 是 `game.droid`），运行仓库里的 `apply_direct_sprite.csx`，它会把加载函数写入 `gml_GlobalScript_direct_sprite_runtime`。

若要处理副本、保留原文件，可以在组件根目录用 UndertaleModCli：

```bash
UndertaleModCli load input/data.win -s "$PWD/apply_direct_sprite.csx" -o output/data.win
```

`sprites/face.png` 是一张横向图条，8 帧从左到右排列，原点 (16, 24)。在 Create 事件里加载一次，之后即可按普通精灵绘制、按普通动画播放：

```gml
// Create
external_sprite = direct_sprite_load_image("sprites/face.png", 8, 16, 24);
if (external_sprite >= 0) sprite_index = external_sprite;
```

```gml
// Clean Up
if (external_sprite >= 0) sprite_delete(external_sprite);
```

如果每帧各存一张 PNG，改用 `direct_sprite_load_sequence(prefix, count, ox, oy, resolve)`，它会按 `0.png`、`1.png` 的顺序把它们合并成一段动画。`resolve` 由游戏提供，负责把文件名转换成当前平台能读取的路径。两个加载函数在读取失败时都返回 `-1`。

像 Plaudite 剧情 CG 这样的大图不要一次全部载入。用 `DirectSpriteFrameCache` 只保留当前显示的一帧，通过 `get_image(slot, key, ox, oy)` 取图，换帧时自动释放该槽位的旧图，退出时调用 `release()`。缓存实现在 `modify_gmls/direct_sprite_runtime.gml`，Plaudite 用到的帧和噪声纹理在 `modify_gmls/plaudite.gml`。

## Android 原生扩展

Android 平台用一个 Rust 库配合 Java 桥，从应用的外部文件目录查找图片，并按 Sprite 编号读取原点、帧数和动画速度。

### 构建与注册

准备好 Android NDK，将 `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` 指向 NDK 中对应游戏 API 级别的 arm64 Clang，然后在仓库根目录构建：

```bash
rustup target add aarch64-linux-android
cargo build --release --target aarch64-linux-android
```

产物是 `target/aarch64-linux-android/release/libTVOSpriteDirect.so`。接着在 GameMaker 扩展的 Android 设置中：

1. 用 **Add Source** 加入 `gamemaker_android_source/`，扩展类名填 `TVOSpriteDirect`。
2. 通过扩展的 Android `ProjectFiles`，把 `.so` 放到生成工程的 `src/main/jniLibs/arm64-v8a/libTVOSpriteDirect.so`。
3. 注册下面这些方法。GML 函数名与 Java 方法名相同，数值都用 GameMaker 的 Real 类型。

| 方法 | 入参 → 返回 | 用途 |
| --- | --- | --- |
| `tvo_sprite_direct_set_base` | 编号 0 的 Sprite → Real | 设编号起点 |
| `tvo_sprite_direct_probe` / `tvo_sprite_direct_count` | 无 → Real | 找到了多少个外部 Sprite |
| `tvo_sprite_direct_valid` / `tvo_sprite_direct_index` / `tvo_sprite_direct_frames` | Sprite → Real | 是否可用、对应编号、帧数 |
| `tvo_sprite_direct_origin_x` / `tvo_sprite_direct_origin_y` | Sprite → Real | 原点 |
| `tvo_sprite_direct_speed` / `tvo_sprite_direct_speed_type` / `tvo_sprite_direct_split` | Sprite → Real | 动画速度、速度单位、分帧标记 |
| `tvo_sprite_direct_audio_path` | 相对路径 String → 路径 String | 取外部文件路径（图片也用这个接口） |

### 资源包布局

资源放在 Android 为应用分配的外部文件目录（`getExternalFilesDir(null)`），图片使用 8 位 RGBA PNG。下面的例子里，12 号精灵是一张横向图条，34 号是两张单帧图：

```text
sprite-specs.tsv
sprite_strips/
└── 12.png
sprite_frames/
└── 34/
    ├── 0.png
    └── 1.png
```

`sprite-specs.tsv` 首行是表头，各列用制表符分隔。编号、帧数、原点和动画速度都取自游戏原有的 Sprite：

```tsv
index	name	frames	ox	oy	playback_speed	playback_type
12	sp_face	8	16	24	30	0
34	sp_blink	2	8	8	12	0
```

采用上面这种布局时，加载传入 `""`。TVODroid 把两个图片目录放在 `TVODroid_Res/` 下，因此传入 `"TVODroid_Res/"`；两种情况下 TSV 都放在外部文件目录的顶层。

游戏启动时调用一次 `tvo_sprite_direct_set_base`，参数为资源表里编号为 0 的 Sprite；之后 `tvo_sprite_direct_probe()` 返回找到的可用精灵数。对象可以在 Create 事件里按原 Sprite 的编号加载图片并恢复动画速度：

```gml
var spec = direct_sprite_native_spec(sprite_index);
external_sprite = direct_sprite_native_load(spec, "");
if (external_sprite >= 0)
{
    sprite_set_speed(external_sprite, spec[4], spec[5]);
    sprite_index = external_sprite;
}
```

和前面一样，`external_sprite` 要在 Clean Up 事件里释放。
