// The caller owns the returned sprite. A failed load returns -1.
function direct_sprite_load_image(_path, _frames, _ox, _oy)
{
    if (_path == "" || _frames < 1) return -1;
    var _target = surface_get_target();
    if (_target != -1) surface_reset_target();
    var _handle = sprite_add(_path, _frames, false, false, _ox, _oy);
    if (_target != -1 && surface_exists(_target)) surface_set_target(_target);
    return _handle;
}

// _resolve maps a relative PNG filename to a runner-readable path.
function direct_sprite_load_sequence(_prefix, _count, _ox, _oy, _resolve)
{
    if (_count < 1) return -1;
    var _path = _resolve(_prefix + "0.png");
    if (_path == "") return -1;
    var _target = surface_get_target();
    if (_target != -1) surface_reset_target();
    var _handle = sprite_add(_path, 1, false, false, _ox, _oy);
    for (var _i = 1; _handle >= 0 && _i < _count; _i++)
    {
        _path = _resolve(_prefix + string(_i) + ".png");
        var _part = (_path == "") ? -1 : sprite_add(_path, 1, false, false, _ox, _oy);
        if (_part < 0)
        {
            sprite_delete(_handle);
            _handle = -1;
            break;
        }
        sprite_merge(_handle, _part);
        sprite_delete(_part);
    }
    if (_target != -1 && surface_exists(_target)) surface_set_target(_target);
    return _handle;
}

// Each slot owns one image, including its origin. Cache misses until the key changes.
function DirectSpriteFrameCache(_count, _resolve) constructor
{
    handles = array_create(_count, -1);
    keys = array_create(_count, undefined);
    resolve_path = _resolve;

    static get_image = function(_slot, _key, _ox, _oy)
    {
        var _previous = handles[_slot];
        if (keys[_slot] == _key && (_previous < 0 || sprite_exists(_previous))) return _previous;
        var _image = direct_sprite_load_image(resolve_path(_key), 1, _ox, _oy);
        if (_previous >= 0 && sprite_exists(_previous)) sprite_delete(_previous);
        handles[_slot] = _image;
        keys[_slot] = _key;
        return _image;
    };

    static release = function()
    {
        for (var _i = 0; _i < array_length(handles); _i++)
        {
            var _image = handles[_i];
            if (_image >= 0 && sprite_exists(_image)) sprite_delete(_image);
            handles[_i] = -1;
            keys[_i] = undefined;
        }
    };
}
