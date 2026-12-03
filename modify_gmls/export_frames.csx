using System;
using System.IO;
using ImageMagick;
using UndertaleModLib.Models;

static class DirectSpriteFrames
{
    // The host supplies sprite metadata, strip path, and the destination for each PNG.
    public static void Export(UndertaleSprite sprite, string path, Action<int, byte[]> store)
    {
        using var strip = new MagickImage(path);
        if (strip.Width != checked(sprite.Width * sprite.Textures.Count) || strip.Height != sprite.Height)
            throw new InvalidDataException("Unexpected frame geometry for " + sprite.Name.Content);
        for (int i = 0; i < sprite.Textures.Count; i++)
        {
            using var frame = strip.Clone();
            frame.Crop(new MagickGeometry(checked((int)sprite.Width * i), 0, sprite.Width, sprite.Height));
            frame.ResetPage();
            frame.Settings.SetDefine(MagickFormat.Png, "exclude-chunk", "all");
            store(i, frame.ToByteArray(MagickFormat.Png));
        }
    }
}
