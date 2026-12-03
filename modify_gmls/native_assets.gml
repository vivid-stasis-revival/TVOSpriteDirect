// Requires the GameMaker extension declarations bound to the JNI proxy.
function direct_sprite_native_spec(_asset)
{
    if (tvo_sprite_direct_valid(_asset) == 0) return undefined;
    return [tvo_sprite_direct_index(_asset), tvo_sprite_direct_frames(_asset),
            tvo_sprite_direct_origin_x(_asset), tvo_sprite_direct_origin_y(_asset),
            tvo_sprite_direct_speed(_asset), tvo_sprite_direct_speed_type(_asset),
            tvo_sprite_direct_split(_asset)];
}

function direct_sprite_native_path(_relative)
{
    return tvo_sprite_direct_audio_path(_relative);
}

// _media_root is "" for a flat pack or a relative directory ending with "/".
function direct_sprite_native_load(_spec, _media_root)
{
    if (is_undefined(_spec)) return -1;
    var _id = string(_spec[0]);
    if (_spec[6] == 0)
        return direct_sprite_load_image(direct_sprite_native_path(_media_root + "sprite_strips/" + _id + ".png"),
                                        _spec[1], _spec[2], _spec[3]);
    return direct_sprite_load_sequence(_media_root + "sprite_frames/" + _id + "/", _spec[1],
                                      _spec[2], _spec[3], direct_sprite_native_path);
}
