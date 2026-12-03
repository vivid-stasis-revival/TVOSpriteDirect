// Call in the gimmick instance's Create event. The host supplies its media lookup.
function direct_sprite_plaudite_init(_resolve, _fallback_texture, _noise)
{
    plaudite_cache = new DirectSpriteFrameCache(6, _resolve);
    plaudite_fallback_texture = _fallback_texture;
    plaudite_noise_asset = _noise;

    plaudite_noise_texture = function()
    {
        var _image = plaudite_cache.get_image(5, "plaudite/noise_atlas", 0, 0);
        if (_image >= 0) return sprite_get_texture(_image, 0);
        return plaudite_fallback_texture(plaudite_noise_asset, 0);
    };

    plaudite_frame = function(_slot, _asset, _subimage)
    {
        var _count = sprite_get_number(_asset);
        if (_count < 1) return -1;
        var _frame = ((floor(_subimage) mod _count) + _count) mod _count;
        var _key = "plaudite/" + sprite_get_name(_asset) + "/" + string(_frame);
        return plaudite_cache.get_image(_slot, _key, sprite_get_xoffset(_asset), sprite_get_yoffset(_asset));
    };
}
