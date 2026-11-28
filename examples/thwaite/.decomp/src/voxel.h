/* The voxel picture (voxel.c): tiles and sprites extruded one voxel deep, in perspective. */
#ifndef THW_VOXEL_H
#define THW_VOXEL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "gfx.h"

struct voxel_opts {
    float tilt_deg;       /* about the x axis, around the screen's middle: positive, the camera below */
    float fov_deg;        /* vertical */
    float distance;       /* the camera's distance, as a fraction of the one where the screen just fills the width */
    float ground_depth;   /* how far back the ground goes, in voxels (1: not at all) */
    bool shadows;         /* a light from 45 degrees, up and to the left, casting shadows */
    float outline;        /* how much a voxel's edges darken, 0-1 */
};

/* After gl.c has loaded the functions and CHR. `program` builds a GL program, and puts any
 * error in `error`. */
bool voxel_init(char *error, size_t error_len, unsigned (*program)(const char *, const char *));
void voxel_destroy(void);
/* Draws the screen into framebuffer `fbo`, w x h. `pal`: the 32 palette entries as RGB. */
bool voxel_draw(const struct gfx *g, uintptr_t fbo, int w, int h, const float pal[32 * 3], const struct voxel_opts *o);

#endif
