package ${YYAndroidPackageName};

/**
 * GameMaker Android extension proxy for libTVOSpriteDirect.so.
 *
 * Select this file's containing folder with GameMaker's Add Source command,
 * set the extension class name to TVOSpriteDirect, and map the GML functions
 * to the public methods below.
 */
public final class TVOSpriteDirect {
    private static final String JNI_CLASS_PROPERTY = "com.tvodroid.sprite.direct.jni_class";

    static {
        System.setProperty(JNI_CLASS_PROPERTY, TVOSpriteDirect.class.getName());
        try {
            System.loadLibrary("TVOSpriteDirect");
        } finally {
            System.clearProperty(JNI_CLASS_PROPERTY);
        }
    }

    private static native double nativeSetBase(double spriteZero);
    private static native double nativeProbe();
    private static native double nativeValid(double asset);
    private static native double nativeIndex(double asset);
    private static native double nativeFrames(double asset);
    private static native double nativeOriginX(double asset);
    private static native double nativeOriginY(double asset);
    private static native double nativeSpeed(double asset);
    private static native double nativeSpeedType(double asset);
    private static native double nativeSplit(double asset);
    private static native double nativeCount();
    private static native String nativeAudioPath(String relativePath);

    public double tvo_sprite_direct_set_base(double spriteZero) {
        return nativeSetBase(spriteZero);
    }

    public double tvo_sprite_direct_probe() {
        return nativeProbe();
    }

    public double tvo_sprite_direct_valid(double asset) {
        return nativeValid(asset);
    }

    public double tvo_sprite_direct_index(double asset) {
        return nativeIndex(asset);
    }

    public double tvo_sprite_direct_frames(double asset) {
        return nativeFrames(asset);
    }

    public double tvo_sprite_direct_origin_x(double asset) {
        return nativeOriginX(asset);
    }

    public double tvo_sprite_direct_origin_y(double asset) {
        return nativeOriginY(asset);
    }

    public double tvo_sprite_direct_speed(double asset) {
        return nativeSpeed(asset);
    }

    public double tvo_sprite_direct_speed_type(double asset) {
        return nativeSpeedType(asset);
    }

    public double tvo_sprite_direct_split(double asset) {
        return nativeSplit(asset);
    }

    public double tvo_sprite_direct_count() {
        return nativeCount();
    }

    public String tvo_sprite_direct_audio_path(String relativePath) {
        return nativeAudioPath(relativePath);
    }
}
