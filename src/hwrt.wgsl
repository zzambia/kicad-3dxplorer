// KiCad 3Dxplorer: path tracing with the graphics card's ray-tracing hardware
// (wgpu ray queries: Vulkan, Direct3D 12 or Metal, whichever the machine has).
// It follows gpu_pt.hlsl step by step (same materials, studio light, key
// light, see-through parts and tone curve), so both give the same picture;
// here the graphics driver builds the acceleration structure and finds the
// hits, instead of the hand-written BVH traversal.

enable wgpu_ray_query;

struct Frame {
    eye: vec4f,        // eye xyz, focal length (pixels)
    right: vec4f,      // right xyz, parallel-view scale
    up: vec4f,         // up xyz, parallel-view step back
    fwd: vec4f,        // forward xyz, 1 = perspective
    key: vec4f,        // key light (towards the light) xyz, picture centre x
    fill: vec4f,       // fill light xyz, picture centre y
    bg_top: vec4f,     // background top rgb, studio side (+1 above, -1 below)
    bg_bottom: vec4f,  // background bottom rgb
    u: vec4u,          // seed, bounces, highlighted object (0xffffffff none), objects with an opacity
    v: vec4u,          // width, height, developer view (0 = none)
    light: vec4f,      // key light colour x strength, its angular size
    env: vec4f,        // surroundings: brightness, soft boxes, outdoor sky (0..1)
}

@group(0) @binding(0) var tlas: acceleration_structure;
@group(0) @binding(1) var<uniform> fr: Frame;
// 8 numbers per corner: position xyz, uv, corner normal xyz (zero: flat).
@group(0) @binding(2) var<storage, read> verts: array<f32>;
// 8 numbers per triangle: normal xyz, colour, object, flags, shine, unused.
@group(0) @binding(3) var<storage, read> tris: array<u32>;
@group(0) @binding(4) var<storage, read> alphas: array<f32>;
@group(0) @binding(5) var tex0: texture_2d<f32>;
@group(0) @binding(6) var tex1: texture_2d<f32>;
@group(0) @binding(7) var smp: sampler;
// Running sum of samples: rgb, count.
@group(0) @binding(8) var<storage, read_write> accum: array<vec4f>;
// The averaged picture, one BGRA pixel per number.
@group(0) @binding(9) var<storage, read_write> outp: array<u32>;

const PI = 3.14159265;
const SOLID = 0.995;
const HIDDEN = 0.005;

fn unpack_rgb(c: u32) -> vec3f {
    return vec3f(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)) / 255.0;
}

fn alpha_of(obj: u32) -> f32 {
    if (obj == 0u || obj > fr.u.w) { return 1.0; }
    return clamp(alphas[obj - 1u], 0.0, 1.0);
}

fn gold_like(c: vec3f) -> bool { return c.r > 0.55 && c.g > 0.40 && c.b < 0.50 && c.r > c.b + 0.25; }

// The studio's sky and floor alone (soft light from all around).
fn sky(dir: vec3f) -> vec3f {
    let up = dir.z * fr.bg_top.w;
    let horizon = vec3f(0.50, 0.52, 0.56);
    var c: vec3f;
    var tint: vec3f;
    if (up >= 0.0) {
        c = mix(horizon, vec3f(0.95, 0.96, 1.0), clamp(up, 0.0, 1.0));
        tint = vec3f(0.62, 0.80, 1.20);
    } else {
        c = mix(horizon * 0.8, vec3f(0.12, 0.12, 0.13), clamp(-up * 2.5, 0.0, 1.0));
        tint = vec3f(1.05, 0.95, 0.80);
    }
    // Outdoors: a bluer sky above, warmer ground below.
    c = mix(c, c * tint, fr.env.z);
    return c * fr.env.x;
}

// The studio with its soft boxes and strip light, as shiny metal sees it.
fn studio(dir_in: vec3f, rough: f32) -> vec3f {
    var c = sky(dir_in);
    var dir = dir_in;
    dir.z *= fr.bg_top.w;
    let w = 0.015 + rough * rough * 0.9;
    var key = fr.key.xyz;
    key.z *= fr.bg_top.w;
    let s2 = normalize(vec3f(0.70, -0.40, 0.58));
    let fade = 1.0 - rough * 0.7;
    let wk = w + max(0.0, fr.light.w - 0.06) * 0.8;
    c += 5.0 / 3.2 * fr.light.rgb * fade * smoothstep(1.0 - wk, 1.0 - wk * 0.25, dot(dir, key));
    c += 2.5 * fr.env.y * fade * smoothstep(1.0 - w, 1.0 - w * 0.25, dot(dir, s2));
    let up = dir.z;
    let soft = 0.03 + rough * 0.35;
    c += 2.2 * fr.env.y * fade * smoothstep(0.16 - soft, 0.16, up) * (1.0 - smoothstep(0.30, 0.30 + soft, up));
    return c;
}

fn tonemap(x_in: vec3f) -> vec3f {
    // Filmic curve (ACES fit), then back to the screen's gamma.
    let x = x_in * 0.85;
    let m = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
    return pow(m, vec3f(1.0 / 2.2));
}

// ---------------------------------------------------------------- random numbers

fn pcg(s: ptr<function, u32>) -> u32 {
    *s = *s * 747796405u + 2891336453u;
    let w = ((*s >> ((*s >> 28u) + 4u)) ^ *s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn rnd(s: ptr<function, u32>) -> f32 { return f32(pcg(s) >> 8u) / 16777216.0; }

fn tangent_to_world(n: vec3f, v: vec3f) -> vec3f {
    let up = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    return tx * v.x + ty * v.y + n * v.z;
}

fn sample_cosine(n: vec3f, s: ptr<function, u32>) -> vec3f {
    let u1 = rnd(s);
    let u2 = rnd(s);
    let r = sqrt(u1);
    let phi = 2.0 * PI * u2;
    return tangent_to_world(n, vec3f(r * cos(phi), r * sin(phi), sqrt(max(0.0, 1.0 - u1))));
}

// A half vector from the GGX distribution of roughness a = rough².
fn sample_ggx(n: vec3f, a: f32, s: ptr<function, u32>) -> vec3f {
    let u1 = rnd(s);
    let u2 = rnd(s);
    let phi = 2.0 * PI * u2;
    let ct = sqrt((1.0 - u1) / (1.0 + (a * a - 1.0) * u1));
    let st = sqrt(max(0.0, 1.0 - ct * ct));
    return tangent_to_world(n, vec3f(st * cos(phi), st * sin(phi), ct));
}

// ---------------------------------------------------------------- surfaces

struct Hit {
    p: vec3f,
    n: vec3f,       // shading normal, towards the ray's origin
    ng: vec3f,      // geometric normal, same side
    albedo: vec3f,
    metal: f32,
    rough: f32,
}

fn vpos(i: u32) -> vec3f { let b = i * 8u; return vec3f(verts[b], verts[b + 1u], verts[b + 2u]); }
fn vuv(i: u32) -> vec2f { let b = i * 8u; return vec2f(verts[b + 3u], verts[b + 4u]); }
fn vnorm(i: u32) -> vec3f { let b = i * 8u; return vec3f(verts[b + 5u], verts[b + 6u], verts[b + 7u]); }

// The material at a hit, as in the rasterised realistic look. Returns false
// where there is no material (a hole in the board).
fn surface_at(tri: u32, bary: vec2f, p: vec3f, rd: vec3f, h: ptr<function, Hit>) -> bool {
    let w1 = bary.x;
    let w2 = bary.y;
    let w0 = 1.0 - w1 - w2;
    let i0 = tri * 3u;
    let a = vpos(i0);
    let b = vpos(i0 + 1u);
    let c = vpos(i0 + 2u);
    var ng = normalize(cross(b - a, c - a));
    if (dot(ng, rd) > 0.0) { ng = -ng; }
    let cn = vnorm(i0) * w0 + vnorm(i0 + 1u) * w1 + vnorm(i0 + 2u) * w2;
    var n = select(ng, normalize(cn), dot(cn, cn) > 0.25);
    if (dot(n, ng) < 0.0) { n = -n; }
    (*h).p = p;
    (*h).n = n;
    (*h).ng = ng;
    let ti = tri * 8u;
    let obj = tris[ti + 4u];
    let flags = tris[ti + 5u];
    let shine = bitcast<f32>(tris[ti + 6u]);
    var base = unpack_rgb(tris[ti + 3u]);
    if (fr.u.z == obj && obj != 0u) { base = vec3f(base.r * 0.45 + 0.20, base.g * 0.45 + 0.55, base.b * 0.45 + 0.85); }
    let tex = flags & 255u;
    let decal = (flags & 256u) != 0u;
    (*h).metal = 0.0;
    (*h).rough = 0.5;
    if (tex != 0u) {
        let uv = vuv(i0) * w0 + vuv(i0 + 1u) * w1 + vuv(i0 + 2u) * w2;
        var col: vec4f;
        if (tex == 1u) { col = textureSampleLevel(tex0, smp, uv, 0.0); } else { col = textureSampleLevel(tex1, smp, uv, 0.0); }
        if (col.a < 0.498) { return false; }
        base = col.rgb / col.a;
        let lum = dot(base, vec3f(0.3, 0.59, 0.11));
        let sat = max(base.r, max(base.g, base.b)) - min(base.r, min(base.g, base.b));
        if (gold_like(base) || (sat < 0.12 && lum > 0.45 && lum < 0.82)) {
            (*h).metal = 1.0;
            (*h).rough = 0.32;
        } else if (lum > 0.82) {
            (*h).rough = 0.75;
        } else {
            (*h).rough = 0.42;
        }
    } else if (decal) {
        (*h).rough = 0.8;
    } else {
        let lum = dot(base, vec3f(0.3, 0.59, 0.11));
        let sat = max(base.r, max(base.g, base.b)) - min(base.r, min(base.g, base.b));
        let metallic = shine >= 0.3 && (gold_like(base) || (sat < 0.15 && lum > 0.4 && lum < 0.9));
        if (metallic) {
            (*h).metal = 1.0;
            (*h).rough = select(0.30, 0.07, shine >= 0.65);
        } else {
            (*h).rough = select(0.7, 0.5, shine >= 0.3);
        }
    }
    (*h).albedo = pow(clamp(base, vec3f(0.0), vec3f(1.0)), vec3f(2.2));
    return true;
}

// Whether a ray stops at this hit: hidden parts, holes in the board and (by
// chance, by their opacity) see-through parts are passed through.
// Note: all ray queries are written out in `trace` itself. Some drivers
// (Adreno on Vulkan) lose the device when ray queries sit in functions
// called from more than one place.
fn stops(tri: u32, bary: vec2f, p: vec3f, rd: vec3f, s: ptr<function, u32>, h: ptr<function, Hit>) -> bool {
    let alpha = alpha_of(tris[tri * 8u + 4u]);
    if (alpha <= HIDDEN || (alpha < SOLID && rnd(s) > alpha)) { return false; }
    return surface_at(tri, bary, p, rd, h);
}

fn brdf_eval(h: Hit, V: vec3f, L: vec3f) -> vec3f {
    let NdotL = dot(h.n, L);
    let NdotV = max(dot(h.n, V), 1e-3);
    if (NdotL <= 0.0) { return vec3f(0.0); }
    let H = normalize(L + V);
    let a = max(h.rough * h.rough, 0.002);
    let a2 = a * a;
    let NdotH = clamp(dot(h.n, H), 0.0, 1.0);
    let dn = NdotH * NdotH * (a2 - 1.0) + 1.0;
    let D = a2 / (PI * dn * dn);
    let k = (h.rough + 1.0) * (h.rough + 1.0) / 8.0;
    let G = (NdotL / (NdotL * (1.0 - k) + k)) * (NdotV / (NdotV * (1.0 - k) + k));
    let F0 = mix(vec3f(0.04), h.albedo, h.metal);
    let F = F0 + (1.0 - F0) * pow(1.0 - clamp(dot(V, H), 0.0, 1.0), 5.0);
    return D * F * G / (4.0 * NdotL * NdotV) + (1.0 - F) * (1.0 - h.metal) * h.albedo / PI;
}

// ---------------------------------------------------------------- the path tracer

// One more sample for every pixel, added into the running sum.
@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3u) {
    let w = fr.v.x;
    let hgt = fr.v.y;
    if (id.x >= w || id.y >= hgt) { return; }
    var s = (id.y * 9781u + id.x * 6271u) ^ (fr.u.x * 26699u) ^ 0x9e3779b9u;
    pcg(&s);
    let sx = f32(id.x) + rnd(&s);
    let sy = f32(id.y) + rnd(&s);
    var ro: vec3f;
    var rd: vec3f;
    if (fr.fwd.w > 0.5) {
        ro = fr.eye.xyz;
        rd = normalize(fr.fwd.xyz + fr.right.xyz * (sx - fr.key.w) / fr.eye.w + fr.up.xyz * (fr.fill.w - sy) / fr.eye.w);
    } else {
        rd = fr.fwd.xyz;
        ro = fr.eye.xyz + fr.right.xyz * (sx - fr.key.w) / fr.right.w + fr.up.xyz * (fr.fill.w - sy) / fr.right.w - rd * fr.up.w;
    }
    var radiance = vec3f(0.0);
    var through = vec3f(1.0);
    var primary_miss = false;
    var last_rough = 0.0;
    var last_specular = true;
    for (var bounce = 0u; bounce < fr.u.y; bounce++) {
        // Nearest surface the ray really stops at.
        var h: Hit;
        var found = false;
        var hit_tri = 0u;
        var tmin = 0.0;
        for (var k = 0; k < 8; k++) {
            var q: ray_query;
            rayQueryInitialize(&q, tlas, RayDesc(RAY_FLAG_FORCE_OPAQUE, 0xffu, tmin, 1e6, ro, rd));
            while (rayQueryProceed(&q)) {}
            let hit = rayQueryGetCommittedIntersection(&q);
            if (hit.kind == RAY_QUERY_INTERSECTION_NONE) { break; }
            if (stops(hit.primitive_index, hit.barycentrics, ro + rd * hit.t, rd, &s, &h)) {
                found = true;
                hit_tri = hit.primitive_index;
                break;
            }
            tmin = hit.t + max(1e-4, hit.t * 1e-5);
        }
        // Developer views (KX_RT_VIEW): what the camera ray stops at.
        if (fr.v.z != 0u && bounce == 0u) {
            var dbg = vec3f(0.0);
            if (found) {
                if (fr.v.z == 1u) { dbg = pow(h.albedo, vec3f(1.0 / 2.2)); }
                else if (fr.v.z == 2u) { dbg = h.n * 0.5 + 0.5; }
                else { dbg = vec3f(f32(tris[hit_tri * 8u + 5u] & 255u) * 0.4, h.metal, h.rough); }
            } else {
                dbg = vec3f(1.0, 0.0, 1.0);
            }
            let i = id.y * w + id.x;
            accum[i] = accum[i] + vec4f(dbg, 1.0);
            return;
        }
        if (!found) {
            if (bounce == 0u) {
                primary_miss = true;
            } else if (last_specular) {
                radiance += through * studio(rd, last_rough * 0.5);
            } else {
                radiance += through * sky(rd);
            }
            break;
        }
        let V = -rd;
        // The key light: a small disc, for soft shadows.
        let L = normalize(fr.key.xyz + tangent_to_world(fr.key.xyz, vec3f((rnd(&s) - 0.5) * fr.light.w, (rnd(&s) - 0.5) * fr.light.w, 0.0)));
        if (dot(h.ng, L) > 0.0) {
            // The shadow ray, passing through what a ray passes through.
            var lit = true;
            var st = 0.0;
            let so = h.p + h.ng * 2e-4;
            for (var k = 0; k < 8; k++) {
                var sq: ray_query;
                rayQueryInitialize(&sq, tlas, RayDesc(RAY_FLAG_FORCE_OPAQUE, 0xffu, st, 1e6, so, L));
                while (rayQueryProceed(&sq)) {}
                let sh = rayQueryGetCommittedIntersection(&sq);
                if (sh.kind == RAY_QUERY_INTERSECTION_NONE) { break; }
                var blocker: Hit;
                if (stops(sh.primitive_index, sh.barycentrics, so + L * sh.t, L, &s, &blocker)) {
                    lit = false;
                    break;
                }
                st = sh.t + max(1e-4, sh.t * 1e-5);
            }
            if (lit) {
                radiance += through * brdf_eval(h, V, L) * clamp(dot(h.n, L), 0.0, 1.0) * fr.light.rgb;
            }
        }
        // A little light from the viewer's side, as in the raster look.
        radiance += through * (1.0 - h.metal) * h.albedo * clamp(dot(h.n, fr.fill.xyz), 0.0, 1.0) * 0.25;
        // Next direction: the glossy lobe or the diffuse one.
        let F0 = mix(vec3f(0.04), h.albedo, h.metal);
        let p_spec = select(mix(0.08, 0.3, 1.0 - h.rough), 1.0, h.metal > 0.5);
        let a = max(h.rough * h.rough, 0.002);
        if (rnd(&s) < p_spec) {
            let H = sample_ggx(h.n, a, &s);
            let Ld = reflect(-V, H);
            let NdotL = dot(h.n, Ld);
            let NdotV = max(dot(h.n, V), 1e-3);
            if (NdotL <= 0.0) { break; }
            let VdotH = clamp(dot(V, H), 0.0, 1.0);
            let NdotH = clamp(dot(h.n, H), 0.0, 1.0);
            let k = (h.rough + 1.0) * (h.rough + 1.0) / 8.0;
            let G = (NdotL / (NdotL * (1.0 - k) + k)) * (NdotV / (NdotV * (1.0 - k) + k));
            let F = F0 + (1.0 - F0) * pow(1.0 - VdotH, 5.0);
            through *= F * G * VdotH / max(NdotH * NdotV, 1e-4) / p_spec;
            // Non-metals reflect less, as in the raster look.
            if (h.metal < 0.5) { through *= 0.5 * (1.0 - h.rough); }
            rd = Ld;
            last_specular = true;
            last_rough = h.rough;
        } else {
            rd = sample_cosine(h.n, &s);
            through *= (1.0 - h.metal) * h.albedo / (1.0 - p_spec);
            last_specular = false;
        }
        ro = h.p + h.ng * 2e-4 * sign(dot(h.ng, rd) + 1e-9);
        // Russian roulette after a few bounces.
        if (bounce >= 2u) {
            let q = clamp(max(through.r, max(through.g, through.b)), 0.0, 1.0);
            if (rnd(&s) > q) { break; }
            through /= max(q, 1e-3);
        }
    }
    var display: vec3f;
    if (primary_miss) {
        let t = (sy - 0.5) / max(f32(hgt) - 1.0, 1.0);
        display = mix(fr.bg_top.rgb, fr.bg_bottom.rgb, clamp(t, 0.0, 1.0));
    } else {
        // Very bright rare samples (fireflies) are tamed before the tone curve.
        display = tonemap(min(radiance, vec3f(8.0)));
    }
    let i = id.y * w + id.x;
    accum[i] = accum[i] + vec4f(display, 1.0);
}

// The running sum, averaged, as BGRA bytes.
@compute @workgroup_size(8, 8)
fn resolve(@builtin(global_invocation_id) id: vec3u) {
    let w = fr.v.x;
    if (id.x >= w || id.y >= fr.v.y) { return; }
    let i = id.y * w + id.x;
    let a = accum[i];
    let c = clamp(a.rgb / max(a.w, 1.0), vec3f(0.0), vec3f(1.0));
    let b = vec3u(round(c * 255.0));
    outp[i] = b.z | (b.y << 8u) | (b.x << 16u) | (255u << 24u);
}
