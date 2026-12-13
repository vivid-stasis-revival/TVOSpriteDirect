#define CTVO_SPRITE_RUST 1
#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
// Absolute UTF-8 directories, copied by the core. Returns 1 on success.
int32_t tvo_sprite_direct_configure(const char *documents, const char *bundle);
void tvo_sprite_direct_reset(void);
double tvo_sprite_direct_set_base(double value);
double tvo_sprite_direct_probe(void);
double tvo_sprite_direct_valid(double value);
double tvo_sprite_direct_index(double value);
double tvo_sprite_direct_frames(double value);
double tvo_sprite_direct_origin_x(double value);
double tvo_sprite_direct_origin_y(double value);
double tvo_sprite_direct_speed(double value);
double tvo_sprite_direct_speed_type(double value);
double tvo_sprite_direct_split(double value);
double tvo_sprite_direct_count(void);
// Input is borrowed. A non-null result must be released by the same library.
char *tvo_sprite_direct_audio_path(const char *relative);
void tvo_sprite_direct_free_path(char *path);
#ifdef __cplusplus
}
#endif
