using System;
using System.IO;
using System.Linq;
using UndertaleModLib;
using UndertaleModLib.Compiler;

static class DirectSpriteGml
{
    public const string Entry = "gml_GlobalScript_direct_sprite_runtime";

    public static string Source(UndertaleData data, string directory, bool requireNative = false)
    {
        var functions = data.Extensions.SelectMany(ext => ext.Files).SelectMany(file => file.Functions)
            .Select(fn => fn.Name.Content).ToHashSet(StringComparer.Ordinal);
        var required = new[] { "valid", "index", "frames", "origin_x", "origin_y", "speed", "speed_type", "split", "audio_path" };
        bool native = required.All(suffix => functions.Contains("tvo_sprite_direct_" + suffix));
        if (requireNative && !native)
            throw new InvalidDataException("The target lacks the DirectSprite GameMaker extension declarations.");
        var source = File.ReadAllText(Path.Combine(directory, "direct_sprite_runtime.gml"));
        if (data.GameObjects.Any(obj => obj?.Name?.Content == "obj_plaudite_gimmick"))
            source += "\n" + File.ReadAllText(Path.Combine(directory, "plaudite.gml"));
        return native ? source + "\n" + File.ReadAllText(Path.Combine(directory, "native_assets.gml")) : source;
    }

    public static void Install(UndertaleData data, string source)
    {
        var group = new CodeImportGroup(data) { AutoCreateAssets = true };
        group.QueueReplace(Entry, source);
        var result = group.Import();
        if (!result.Successful) throw new InvalidDataException(result.PrintAllErrors(false));
    }
}
