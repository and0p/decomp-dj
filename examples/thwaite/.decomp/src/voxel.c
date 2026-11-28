/* The voxel picture (.agents/_archive/THWAITE_VOXEL_PLAN.md): every tile and sprite extruded one
 * voxel deep and drawn in perspective, each voxel with a faint outline. Drawn from the same
 * struct gfx as the flat picture, and with the same colours: palette indices, looked up in
 * the frame's palette.
 *
 * - The meshes come from CHR (ROM), built once: for each of the 512 tiles, a front face for
 *   each opaque pixel and a side face wherever an opaque pixel meets a transparent one or
 *   the tile's edge. No back faces: the camera is always in front.
 * - Each frame, the BG cells and sprites on screen are instances, kept in an integer
 *   texture (x, y, attributes, depth) sorted by tile; a tile's instances are one
 *   glDrawArraysInstanced. (Instanced attributes would need GL 3.3; the context is 3.2.)
 * - Layers are slabs in z: sprites behind the BG at -1..0, the BG at 0..1, sprites in front
 *   at 1..2, lower OAM indices a little nearer. The depth test does the priority. The rows
 *   the game marks as ground (gfx.ground_row) go back further: a floor the scene stands on.
 * - The camera is at the height of the screen's middle, looking straight at it, a little
 *   closer than where the screen would just fill the width, with a wide field of view: the
 *   floor below eye level shows its top.
 * - Light comes from 45 degrees up and 45 to the left, in front. A shadow map (the scene's
 *   depth seen from the light) darkens what something else hides from it.
 * - The backdrop (palette entry 0) is the clear colour.
 * - Coordinates are NES pixels: x right, y down (the vertex shader turns y up), z toward
 *   the camera.
 */
#include "voxel.h"

#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "data.h"
#include "glfn.h"

/* One vertex: position in the tile (x, y 0-8; z 0-1), the face (0 front, 1 left, 2 right,
 * 3 top, 4 bottom), and the pixel it belongs to (0-7, 0-7). */
struct vtx {
    uint8_t x, y, z, face;
    uint8_t tx, ty, pad[2];
};

enum { F_FRONT, F_LEFT, F_RIGHT, F_TOP, F_BOTTOM };

#define TILES 512
#define INST_W 64
#define INST_H 32
#define MAX_INST (INST_W * INST_H)
#define SHADOW_SIZE 2048
#define DEEP 32   /* an instance's attr bit: a ground cell */
#define BACKING TILES   /* the mesh, and sort key, for the backdrop-coloured square behind a ground cell's holes */

/* Toward the light: 45 degrees up, 45 degrees to the left of straight ahead. */
static const float LIGHT[3] = {-0.5f, 0.70710678f, 0.5f};

static struct {
    bool ready;
    GLuint prog, depth_prog, vao, vbo, inst_tex, shadow_tex, shadow_fbo;
    GLint u_tile, u_first, u_vp, u_pal, u_outline, u_ground, u_light_vp, u_light_dir, u_shadows;
    GLint d_tile, d_first, d_vp, d_ground;   /* the depth program's */
    GLint u_backing;
    /* each tile's vertices; [BACKING] is one square, a tile's size, for a ground cell's holes */
    unsigned first[TILES + 1], count[TILES + 1];
    bool holes[TILES];   /* the tile has transparent pixels */
} V;

static const char *VS =
    "#version 150\n"
    "in uvec4 a_pos;      // x, y, z, face\n"
    "in uvec2 a_texel;\n"
    "uniform isampler2D inst;\n"
    "uniform int first;\n"
    "uniform mat4 vp;\n"
    "uniform float ground_depth;\n"
    "out vec3 v_local;    // the position in the tile, after the flips\n"
    "out vec3 v_world;\n"
    "out float v_dz;      // voxels back from the slab's front\n"
    "flat out ivec2 v_texel, v_cell;\n"
    "flat out int v_face, v_pal, v_deep;\n"
    "void main() {\n"
    "    int i = first + gl_InstanceID;\n"
    "    ivec4 d = texelFetch(inst, ivec2(i & 63, i >> 6), 0);   // x, y, attr, z (1/1000 px)\n"
    "    vec3 p = vec3(a_pos.xyz);\n"
    "    int face = int(a_pos.w);\n"
    "    ivec2 cell = ivec2(a_texel);\n"
    "    if ((d.z & 4) != 0) { p.x = 8.0 - p.x; cell.x = 7 - cell.x; if (face == 1 || face == 2) face = 3 - face; }\n"
    "    if ((d.z & 8) != 0) { p.y = 8.0 - p.y; cell.y = 7 - cell.y; if (face == 3 || face == 4) face = 7 - face; }\n"
    "    vec2 s = vec2(d.xy) + p.xy;   // screen pixels\n"
    "    gl_ClipDistance[0] = s.x;\n"
    "    gl_ClipDistance[1] = 256.0 - s.x;\n"
    "    gl_ClipDistance[2] = s.y;\n"
    "    gl_ClipDistance[3] = 240.0 - s.y;\n"
    "    bool deep = (d.z & 32) != 0;\n"
    "    v_dz = (1.0 - p.z) * (deep ? ground_depth : 1.0);\n"
    "    v_world = vec3(s.x, -s.y, float(d.w) / 1000.0 + 1.0 - v_dz);\n"
    "    gl_Position = vp * vec4(v_world, 1.0);\n"
    "    v_local = p;\n"
    "    v_texel = ivec2(a_texel);\n"
    "    v_cell = cell;\n"
    "    v_face = face;\n"
    "    v_pal = (d.z & 3) * 4 + ((d.z & 16) != 0 ? 16 : 0);\n"
    "    v_deep = deep ? 1 : 0;\n"
    "}\n";

static const char *FS =
    "#version 150\n"
    "uniform usampler2D chr;\n"
    "uniform sampler2DShadow shadow_map;\n"
    "uniform int tile;\n"
    "uniform vec3 pal[32];\n"
    "uniform float outline;   // how much a voxel's edge darkens (0: none)\n"
    "uniform mat4 light_vp;\n"
    "uniform vec3 light_dir;  // toward the light\n"
    "uniform int shadows;\n"
    "uniform int backing;     // drawing the squares behind the ground's holes\n"
    "in vec3 v_local;\n"
    "in vec3 v_world;\n"
    "in float v_dz;\n"
    "flat in ivec2 v_texel, v_cell;\n"
    "flat in int v_face, v_pal, v_deep;\n"
    "out vec4 frag;\n"
    "const vec3 NORMAL[5] = vec3[5](vec3(0, 0, 1), vec3(-1, 0, 0), vec3(1, 0, 0), vec3(0, 1, 0), vec3(0, -1, 0));\n"
    "void main() {\n"
    "    ivec2 t = v_texel;\n"
    "    int v = int(texelFetch(chr, ivec2((tile & 15) * 8 + t.x, (tile >> 4) * 8 + t.y), 0).r);\n"
    "    // the ground's top: the tile's rows again, going back (where that row is opaque)\n"
    "    if (v_deep != 0 && v_face == 3) {\n"
    "        int r = (t.y + int(v_dz)) & 7;\n"
    "        int w = int(texelFetch(chr, ivec2((tile & 15) * 8 + t.x, (tile >> 4) * 8 + r), 0).r);\n"
    "        if (w != 0) v = w;\n"
    "    }\n"
    "    if (backing != 0) v = 0;   // the backdrop's colour\n"
    "    vec3 c = pal[v_pal + v];\n"
    "    vec3 n = NORMAL[v_face];\n"
    "    float lit = max(dot(n, light_dir), 0.0);\n"
    "    if (shadows != 0 && lit > 0.0) {\n"
    "        vec4 l = light_vp * vec4(v_world + n * 0.3, 1.0);\n"
    "        vec3 sc = l.xyz / l.w * 0.5 + 0.5;\n"
    "        lit *= texture(shadow_map, vec3(sc.xy, sc.z - 0.0008));\n"
    "    }\n"
    "    // ambient plus direct, scaled so a lit front face keeps the palette's colour\n"
    "    c *= (0.62 + 0.5 * lit) / 0.87;\n"
    "    // where in its voxel this fragment is, along the face's two axes (0-1)\n"
    "    vec2 q = v_face == 0 ? v_local.xy - vec2(v_cell)\n"
    "           : v_face < 3  ? vec2(v_local.y - float(v_cell.y), fract(v_dz))\n"
    "                         : vec2(v_local.x - float(v_cell.x), fract(v_dz));\n"
    "    vec2 edge = min(q, 1.0 - q) / max(fwidth(q), vec2(1e-4));   // output pixels to the edge\n"
    "    float e = backing != 0 ? 1.0 : smoothstep(0.0, 1.25, min(edge.x, edge.y));\n"
    "    c *= mix(1.0 - outline, 1.0, e);\n"
    "    frag = vec4(min(c, vec3(1.0)), 1.0);\n"
    "}\n";

/* The shadow pass: depth only. */
static const char *FS_DEPTH =
    "#version 150\n"
    "void main() {}\n";

/* ---- Meshes from CHR ------------------------------------------------------------------- */

static int chr_at(int tile, int x, int y) {
    if (x < 0 || x > 7 || y < 0 || y > 7) return 0;
    return gl_chr_pixels[((tile >> 4) * 8 + y) * 128 + (tile & 15) * 8 + x];
}

static void quad(struct vtx *out, unsigned *n, const uint8_t c[4][3], int face, int tx, int ty) {
    static const int ORDER[6] = {0, 1, 2, 0, 2, 3};
    for (int k = 0; k < 6; k++) {
        const uint8_t *p = c[ORDER[k]];
        out[(*n)++] = (struct vtx){p[0], p[1], p[2], (uint8_t)face, (uint8_t)tx, (uint8_t)ty, {0, 0}};
    }
}

/* All tiles' meshes, one after another. Returns the vertex count; NULL out to count only. */
static unsigned build_meshes(struct vtx *out) {
    unsigned n = 0;
    struct vtx sink[6];
    for (int t = 0; t < TILES; t++) {
        V.first[t] = n;
        for (int y = 0; y < 8; y++)
            for (int x = 0; x < 8; x++) {
                if (!chr_at(t, x, y)) continue;
                uint8_t X0 = (uint8_t)x, X1 = (uint8_t)(x + 1), Y0 = (uint8_t)y, Y1 = (uint8_t)(y + 1);
                struct {
                    int face;
                    bool open;
                    uint8_t c[4][3];
                } f[5] = {
                    {F_FRONT, true, {{X0, Y0, 1}, {X1, Y0, 1}, {X1, Y1, 1}, {X0, Y1, 1}}},
                    {F_LEFT, !chr_at(t, x - 1, y), {{X0, Y0, 0}, {X0, Y0, 1}, {X0, Y1, 1}, {X0, Y1, 0}}},
                    {F_RIGHT, !chr_at(t, x + 1, y), {{X1, Y0, 1}, {X1, Y0, 0}, {X1, Y1, 0}, {X1, Y1, 1}}},
                    {F_TOP, !chr_at(t, x, y - 1), {{X0, Y0, 0}, {X1, Y0, 0}, {X1, Y0, 1}, {X0, Y0, 1}}},
                    {F_BOTTOM, !chr_at(t, x, y + 1), {{X0, Y1, 1}, {X1, Y1, 1}, {X1, Y1, 0}, {X0, Y1, 0}}},
                };
                for (int k = 0; k < 5; k++) {
                    if (!f[k].open) continue;
                    if (out) {
                        quad(out, &n, (const uint8_t(*)[3])f[k].c, f[k].face, x, y);
                    } else {
                        unsigned z = 0;
                        quad(sink, &z, (const uint8_t(*)[3])f[k].c, f[k].face, x, y);
                        n += 6;
                    }
                }
            }
        V.count[t] = n - V.first[t];
        unsigned opaque = 0;
        for (int y = 0; y < 8; y++)
            for (int x = 0; x < 8; x++) opaque += chr_at(t, x, y) != 0;
        V.holes[t] = opaque < 64;
    }
    /* BACKING: a front face the size of a tile, a voxel back from a ground cell's front */
    V.first[BACKING] = n;
    static const uint8_t SQUARE[4][3] = {{0, 0, 0}, {8, 0, 0}, {8, 8, 0}, {0, 8, 0}};
    if (out) quad(out, &n, SQUARE, F_FRONT, 0, 0);
    else n += 6;
    V.count[BACKING] = 6;
    return n;
}

/* Binds the vertex attributes' locations and links again. */
static bool relink(GLuint p) {
    glBindAttribLocation(p, 0, "a_pos");
    glBindAttribLocation(p, 1, "a_texel");
    glLinkProgram(p);
    GLint ok = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    return ok != 0;
}

bool voxel_init(char *error, size_t error_len, unsigned (*program)(const char *, const char *)) {
    memset(&V, 0, sizeof V);
    V.prog = program(VS, FS);
    if (!error[0] && !relink(V.prog)) snprintf(error, error_len, "the voxel program doesn't link");
    if (!error[0]) V.depth_prog = program(VS, FS_DEPTH);
    if (!error[0] && !relink(V.depth_prog)) snprintf(error, error_len, "the voxel shadow program doesn't link");
    if (error[0]) return false;

    unsigned n = build_meshes(NULL);
    struct vtx *verts = malloc(n * sizeof *verts);
    if (!verts) {
        snprintf(error, error_len, "out of memory for the voxel meshes");
        return false;
    }
    build_meshes(verts);
    glGenVertexArrays(1, &V.vao);
    glBindVertexArray(V.vao);
    glGenBuffers(1, &V.vbo);
    glBindBuffer(GL_ARRAY_BUFFER, V.vbo);
    glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)(n * sizeof *verts), verts, 0x88E4 /* GL_STATIC_DRAW */);
    free(verts);
    glVertexAttribIPointer(0, 4, GL_UNSIGNED_BYTE, sizeof(struct vtx), (const void *)0);
    glEnableVertexAttribArray(0);
    glVertexAttribIPointer(1, 2, GL_UNSIGNED_BYTE, sizeof(struct vtx), (const void *)4);
    glEnableVertexAttribArray(1);
    glBindVertexArray(0);
    glBindBuffer(GL_ARRAY_BUFFER, 0);

    glGenTextures(1, &V.inst_tex);
    glBindTexture(GL_TEXTURE_2D, V.inst_tex);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA16I, INST_W, INST_H, 0, GL_RGBA_INTEGER, GL_SHORT, NULL);

    /* the shadow map: a depth texture, compared when sampled (with linear filtering, four
     * comparisons blended) */
    glGenTextures(1, &V.shadow_tex);
    glBindTexture(GL_TEXTURE_2D, V.shadow_tex);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_COMPARE_MODE, GL_COMPARE_REF_TO_TEXTURE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_COMPARE_FUNC, GL_LEQUAL);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_DEPTH_COMPONENT24, SHADOW_SIZE, SHADOW_SIZE, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, NULL);
    glBindTexture(GL_TEXTURE_2D, 0);
    glGenFramebuffers(1, &V.shadow_fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, V.shadow_fbo);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, V.shadow_tex, 0);
    glDrawBuffer(GL_NONE);
    glReadBuffer(GL_NONE);
    bool complete = glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    if (!complete) {
        snprintf(error, error_len, "the voxel shadow map's framebuffer isn't complete");
        return false;
    }

    glUseProgram(V.prog);
    glUniform1i(glGetUniformLocation(V.prog, "chr"), 0);
    glUniform1i(glGetUniformLocation(V.prog, "inst"), 3);
    glUniform1i(glGetUniformLocation(V.prog, "shadow_map"), 4);
    glUniform3fv(glGetUniformLocation(V.prog, "light_dir"), 1, LIGHT);
    V.u_tile = glGetUniformLocation(V.prog, "tile");
    V.u_first = glGetUniformLocation(V.prog, "first");
    V.u_vp = glGetUniformLocation(V.prog, "vp");
    V.u_pal = glGetUniformLocation(V.prog, "pal");
    V.u_outline = glGetUniformLocation(V.prog, "outline");
    V.u_ground = glGetUniformLocation(V.prog, "ground_depth");
    V.u_light_vp = glGetUniformLocation(V.prog, "light_vp");
    V.u_shadows = glGetUniformLocation(V.prog, "shadows");
    V.u_backing = glGetUniformLocation(V.prog, "backing");
    glUseProgram(V.depth_prog);
    glUniform1i(glGetUniformLocation(V.depth_prog, "inst"), 3);
    V.d_tile = glGetUniformLocation(V.depth_prog, "tile");
    V.d_first = glGetUniformLocation(V.depth_prog, "first");
    V.d_vp = glGetUniformLocation(V.depth_prog, "vp");
    V.d_ground = glGetUniformLocation(V.depth_prog, "ground_depth");
    glUseProgram(0);
    V.ready = true;
    return true;
}

void voxel_destroy(void) { memset(&V, 0, sizeof V); }

/* ---- The camera and the light ------------------------------------------------------------ */

/* Matrices are column-major, as GL takes them. */
static void mat_mul(float out[16], const float a[16], const float b[16]) {
    float r[16];
    for (int c = 0; c < 4; c++)
        for (int k = 0; k < 4; k++) r[c * 4 + k] = a[0 * 4 + k] * b[c * 4 + 0] + a[1 * 4 + k] * b[c * 4 + 1] + a[2 * 4 + k] * b[c * 4 + 2] + a[3 * 4 + k] * b[c * 4 + 3];
    memcpy(out, r, sizeof r);
}

static void transform(const float m[16], const float p[3], float out[4]) {
    for (int r = 0; r < 4; r++) out[r] = m[0 * 4 + r] * p[0] + m[1 * 4 + r] * p[1] + m[2 * 4 + r] * p[2] + m[3 * 4 + r];
}

static void normalize(float v[3]) {
    float l = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    v[0] /= l, v[1] /= l, v[2] /= l;
}

static void cross(const float a[3], const float b[3], float out[3]) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}

static void look_at(float m[16], const float eye[3], const float at[3], const float up[3]) {
    float f[3] = {at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]}, s[3], u[3];
    normalize(f);
    cross(f, up, s);
    normalize(s);
    cross(s, f, u);
    float v[16] = {
        s[0], u[0], -f[0], 0,
        s[1], u[1], -f[1], 0,
        s[2], u[2], -f[2], 0,
        -(s[0] * eye[0] + s[1] * eye[1] + s[2] * eye[2]), -(u[0] * eye[0] + u[1] * eye[1] + u[2] * eye[2]),
        f[0] * eye[0] + f[1] * eye[1] + f[2] * eye[2], 1,
    };
    memcpy(m, v, sizeof v);
}

/* The view-projection: from the height of the screen's middle (or tilted about it), looking
 * at it, at `distance` times the distance where the screen's front just fills the width. */
static void camera(float vp[16], const struct voxel_opts *o, float aspect) {
    float t = o->tilt_deg * 3.14159265f / 180.0f;
    float f = 1.0f / tanf(o->fov_deg * 3.14159265f / 360.0f);
    float d = o->distance * 128.0f * f / aspect;
    const float at[3] = {128.0f, -120.0f, 1.0f}, up[3] = {0, 1, 0};
    const float eye[3] = {at[0], at[1] - d * sinf(t), at[2] + d * cosf(t)};
    float view[16];
    look_at(view, eye, at, up);
    float n = d * 0.1f, fa = d + o->ground_depth + 300.0f;
    float proj[16] = {
        f / aspect, 0, 0, 0,
        0, f, 0, 0,
        0, 0, (fa + n) / (n - fa), -1,
        0, 0, 2 * fa * n / (n - fa), 0,
    };
    mat_mul(vp, proj, view);
}

/* The light's view-projection: orthographic along LIGHT, just taking in the scene's box. */
static void light_camera(float vp[16], const struct voxel_opts *o) {
    float back = o->ground_depth + 1.0f;
    const float c[3] = {128.0f, -120.0f, 1.0f - back / 2.0f}, up[3] = {0, 1, 0};
    const float eye[3] = {c[0] + LIGHT[0] * 500.0f, c[1] + LIGHT[1] * 500.0f, c[2] + LIGHT[2] * 500.0f};
    float view[16];
    look_at(view, eye, c, up);
    float lo[3] = {1e9f, 1e9f, 1e9f}, hi[3] = {-1e9f, -1e9f, -1e9f};
    for (int k = 0; k < 8; k++) {
        float p[3] = {(k & 1) ? 256.0f : 0.0f, (k & 2) ? -240.0f : 0.0f, (k & 4) ? 1.0f - back : 2.5f}, q[4];
        transform(view, p, q);
        for (int a = 0; a < 3; a++) {
            if (q[a] < lo[a]) lo[a] = q[a];
            if (q[a] > hi[a]) hi[a] = q[a];
        }
    }
    float l = lo[0] - 1, r = hi[0] + 1, b = lo[1] - 1, t = hi[1] + 1, n = -hi[2] - 1, f = -lo[2] + 1;
    float proj[16] = {
        2 / (r - l), 0, 0, 0,
        0, 2 / (t - b), 0, 0,
        0, 0, -2 / (f - n), 0,
        -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1,
    };
    mat_mul(vp, proj, view);
}

/* ---- A frame --------------------------------------------------------------------------- */

struct inst {
    int16_t x, y, attr, z;
};

bool voxel_draw(const struct gfx *g, uintptr_t fbo, int w, int h, const float pal[32 * 3], const struct voxel_opts *o) {
    if (!V.ready) return false;
    static struct inst list[MAX_INST], sorted[MAX_INST];
    static uint16_t tile_of[MAX_INST];
    unsigned n = 0;

    if (g->bg_on) {
        int sy = g->scroll_y;
        for (int row = 0; row < GFX_MAP_H; row++) {
            int y = ((row * 8 - sy) % 240 + 240) % 240;
            if (y > 232) y -= 240;   /* a row scrolled partly off the top */
            int sx = (g->split_row && y >= g->split_row * 8) ? g->split_scroll_x : g->scroll_x;
            for (int col = 0; col < GFX_MAP_W; col++) {
                int x = ((col * 8 - sx) % 512 + 512) % 512;
                if (x > 504) x -= 512;
                if (x >= 256 || n >= MAX_INST) continue;
                const struct gfx_cell *c = &g->map[row][col];
                int tile = (c->table & 1) * 256 + c->tile;
                if (!V.count[tile]) continue;
                bool deep = row >= g->ground_row && row < g->ground_row + g->ground_rows;
                tile_of[n] = (uint16_t)tile;
                list[n++] = (struct inst){(int16_t)x, (int16_t)y, (int16_t)((c->palette & 3) | (deep ? DEEP : 0)), 0};
                if (deep && V.holes[tile] && n < MAX_INST) {   /* (a slab one voxel deep: its back is the front's) */
                    tile_of[n] = BACKING;
                    list[n++] = (struct inst){(int16_t)x, (int16_t)y, (int16_t)(c->palette & 3), 0};
                }
            }
        }
    }
    if (g->sprites_on) {
        for (int i = 0; i < GFX_SPRITES && n < MAX_INST; i++) {
            const struct gfx_sprite *s = &g->oam[i];
            if (s->y >= 0xEF) continue;
            int tile = (g->sprite_table & 1) * 256 + s->tile;
            if (!V.count[tile]) continue;
            int attr = (s->attr & 3) | 16 | ((s->attr & GFX_SPR_FLIP_X) ? 4 : 0) | ((s->attr & GFX_SPR_FLIP_Y) ? 8 : 0);
            int z = ((s->attr & GFX_SPR_BEHIND) ? -1000 : 1000) + (63 - i) * 4;
            tile_of[n] = (uint16_t)tile;
            list[n++] = (struct inst){s->x, (int16_t)(s->y + 1), (int16_t)attr, (int16_t)z};
        }
    }

    /* sort by tile (counting sort) */
    static unsigned start[TILES + 2];
    memset(start, 0, sizeof start);
    for (unsigned i = 0; i < n; i++) start[tile_of[i] + 1]++;
    for (int t = 0; t <= TILES; t++) start[t + 1] += start[t];
    static unsigned at[TILES + 1];
    memcpy(at, start, sizeof at);
    for (unsigned i = 0; i < n; i++) sorted[at[tile_of[i]]++] = list[i];

    glActiveTexture(GL_TEXTURE0 + 3);
    glBindTexture(GL_TEXTURE_2D, V.inst_tex);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 2);
    if (n) {
        unsigned rows = (n + INST_W - 1) / INST_W;
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, INST_W, (GLsizei)rows, GL_RGBA_INTEGER, GL_SHORT, sorted);
    }
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glActiveTexture(GL_TEXTURE0);

    glDisable(GL_SCISSOR_TEST);
    glDisable(GL_BLEND);
    glDisable(GL_CULL_FACE);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LESS);
    glDepthMask(1);
    glClearDepth(1.0);
    for (int k = 0; k < 4; k++) glEnable(GL_CLIP_DISTANCE0 + (GLenum)k);
    float ground = o->ground_depth < 1.0f ? 1.0f : o->ground_depth;
    glBindVertexArray(V.vao);

    /* the shadow map: the scene's depth from the light */
    float light_vp[16];
    light_camera(light_vp, o);
    if (o->shadows) {
        glBindFramebuffer(GL_FRAMEBUFFER, V.shadow_fbo);
        glViewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        glClear(GL_DEPTH_BUFFER_BIT);
        glEnable(GL_POLYGON_OFFSET_FILL);
        glPolygonOffset(1.5f, 3.0f);
        glUseProgram(V.depth_prog);
        glUniformMatrix4fv(V.d_vp, 1, 0, light_vp);
        glUniform1f(V.d_ground, ground);
        for (int t = 0; t <= TILES; t++) {
            unsigned k = start[t + 1] - start[t];
            if (!k) continue;
            glUniform1i(V.d_tile, t);
            glUniform1i(V.d_first, (GLint)start[t]);
            glDrawArraysInstanced(GL_TRIANGLES, (GLint)V.first[t], (GLsizei)V.count[t], (GLsizei)k);
        }
        glDisable(GL_POLYGON_OFFSET_FILL);
    }

    /* the picture */
    glBindFramebuffer(GL_FRAMEBUFFER, (GLuint)fbo);
    glViewport(0, 0, w, h);
    glClearColor(pal[0], pal[1], pal[2], 1.0f);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    glActiveTexture(GL_TEXTURE0 + 4);
    glBindTexture(GL_TEXTURE_2D, V.shadow_tex);
    glActiveTexture(GL_TEXTURE0);

    float vp[16];
    camera(vp, o, (float)w / (float)h);
    glUseProgram(V.prog);
    glUniformMatrix4fv(V.u_vp, 1, 0, vp);
    glUniformMatrix4fv(V.u_light_vp, 1, 0, light_vp);
    glUniform1i(V.u_shadows, o->shadows);
    glUniform3fv(V.u_pal, 32, pal);
    glUniform1f(V.u_outline, o->outline);
    glUniform1f(V.u_ground, ground);
    for (int t = 0; t <= TILES; t++) {
        unsigned k = start[t + 1] - start[t];
        if (!k) continue;
        glUniform1i(V.u_backing, t == BACKING);
        glUniform1i(V.u_tile, t == BACKING ? 0 : t);
        glUniform1i(V.u_first, (GLint)start[t]);
        glDrawArraysInstanced(GL_TRIANGLES, (GLint)V.first[t], (GLsizei)V.count[t], (GLsizei)k);
    }
    glActiveTexture(GL_TEXTURE0 + 4);
    glBindTexture(GL_TEXTURE_2D, 0);
    glActiveTexture(GL_TEXTURE0);
    glBindVertexArray(0);
    glUseProgram(0);
    for (int k = 0; k < 4; k++) glDisable(GL_CLIP_DISTANCE0 + (GLenum)k);
    glDisable(GL_DEPTH_TEST);
    return true;
}
