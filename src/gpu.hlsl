// KiCad 3Dxplorer: the 3D view drawn by the graphics card (Direct3D 11).
// It follows the software renderer in render.rs step by step: the same
// projection, lighting, see-through pass, edge lines and picture layout, so
// both give the same picture, object ids and depths.

cbuffer Frame : register(b0) {
    float4 eye_focal;    // eye xyz, focal length (pixels)
    float4 right_ortho;  // right xyz, parallel-view scale
    float4 up_near;      // up xyz, near plane
    float4 fwd_persp;    // forward xyz, 1 = perspective
    float4 key_cx;       // key light xyz, picture centre x
    float4 fill_cy;      // fill light xyz, picture centre y
    float4 size;         // drawn width, height (supersampled), parallel view z range
    uint4 modes;         // highlighted object (0xffffffff = none), style, pass, supersampling
    float4 det0;         // sharper patch of texture 0: u0 v0 u1 v1
    float4 det1;
    float4 det_margin;   // patch borders to stay away from: x0 y0 x1 y1
    float4 misc;         // patch 0 on, patch 1 on, line depth tolerance, line half width
    float4 ink;          // line colour
    float4 bg_top;
    float4 bg_bottom;
    uint4 counts;        // objects with an opacity
    // Realistic look.
    float4 real_light;   // fixed key light (towards the light) xyz, 1 = on
    float4 sh_r;         // shadow map: light's right xyz, 1 / half extent
    float4 sh_u;         // light's up xyz, shadow map texel size (0..1)
    float4 sh_f;         // light's forward (into the scene) xyz, 1 / (2 half extent)
    float4 sh_c;         // scene centre xyz, studio side (+1 above, -1 below)
    uint4 pt0;           // path tracing: seed, samples in this pass, bounces
    float4 light_col;    // key light colour x strength, its angular size
    float4 env;          // surroundings: brightness, soft boxes, outdoor sky (0..1)
};

static const float SOLID = 0.995;
static const float HIDDEN = 0.005;
static const uint NONE = 0xffffffff;

struct VertP { float3 pos; float2 uv; float3 n; };
struct TriInfo { float3 normal; uint color; uint obj; uint flags; float shine; float pad; };
struct EdgeInfo { float3 a; uint obj; float3 b; uint hard; float3 n1; float p1; float3 n2; float p2; };

StructuredBuffer<VertP> verts : register(t0);
StructuredBuffer<TriInfo> tris : register(t1);
StructuredBuffer<float> alphas : register(t2);
StructuredBuffer<EdgeInfo> edges : register(t3);
Texture2D<float4> tex0 : register(t4);
Texture2D<float4> tex1 : register(t5);
Texture2D<float4> dtex0 : register(t6);
Texture2D<float4> dtex1 : register(t7);
Texture2D<float> solid_k : register(t8);
Texture2D<float4> src_color : register(t9);
Texture2D<uint> src_ids : register(t10);
Texture2D<float4> ghost_color : register(t11);
Texture2D<uint> ghost_ids : register(t12);
Texture2D<float> shadow_map : register(t13);
// The picture path-traced with ray-tracing hardware (hwrt.rs), BGRA.
Texture2D<float4> hw_color : register(t18);
SamplerState smp : register(s0);
SamplerComparisonState shadow_smp : register(s1);

float alpha_of(uint obj) {
    if (obj == 0 || obj > counts.x) return 1.0;
    return saturate(alphas[obj - 1]);
}

float3 to_view(float3 p) {
    float3 d = p - eye_focal.xyz;
    return float3(dot(d, right_ortho.xyz), dot(d, up_near.xyz), dot(d, fwd_persp.xyz));
}

// Screen position (pixels) and depth value k (1/z, or -z in parallel view).
float3 to_screen(float3 v) {
    if (fwd_persp.w > 0.5) {
        float iw = 1.0 / v.z;
        return float3(key_cx.w + v.x * eye_focal.w * iw, fill_cy.w - v.y * eye_focal.w * iw, iw);
    }
    return float3(key_cx.w + v.x * right_ortho.w, fill_cy.w - v.y * right_ortho.w, -v.z);
}

float4 to_clip(float3 v) {
    if (fwd_persp.w > 0.5) {
        // Reversed depth with no far plane: near things get the larger values.
        return float4(v.x * eye_focal.w / key_cx.w, v.y * eye_focal.w / fill_cy.w, up_near.w, v.z);
    }
    float z = (size.w - v.z) / (size.w - size.z);
    return float4(v.x * right_ortho.w / key_cx.w, v.y * right_ortho.w / fill_cy.w, z, 1.0);
}

float3 unpack_rgb(uint c) {
    return float3(c & 255, (c >> 8) & 255, (c >> 16) & 255) / 255.0;
}

// ---------------------------------------------------------------- surfaces

struct SurfOut {
    float4 pos : SV_Position;
    float3 rgb : COLOR0;            // lit colour (untextured faces)
    float2 uv : TEXCOORD0;
    noperspective float k : TEXCOORD1;
    nointerpolation uint obj : TEXCOORD2;
    nointerpolation uint tex : TEXCOORD3;   // texture + 1, 0 = none
    float3 lit : TEXCOORD4;         // shade, spec, paper
    nointerpolation float alpha : TEXCOORD5;
    // Realistic look: position and normal for lighting at each pixel.
    float3 wpos : TEXCOORD6;
    float3 wn : TEXCOORD7;
    nointerpolation float3 base : COLOR1;   // surface colour (selection tint included)
    nointerpolation float2 mat : TEXCOORD8; // shine, printing (1)
};

SurfOut vs_surface(uint vid : SV_VertexID) {
    SurfOut o;
    TriInfo t = tris[vid / 3];
    VertP p = verts[vid];
    float alpha = alpha_of(t.obj);
    o.obj = t.obj;
    o.tex = t.flags & 255;
    o.uv = p.uv;
    o.alpha = alpha;
    // Solid pass: only solid parts; see-through pass: only the see-through ones.
    bool ghost_pass = modes.z == 1;
    bool keep = alpha > HIDDEN && ((alpha < SOLID) == ghost_pass);
    float3 v = to_view(p.pos);
    o.pos = keep ? to_clip(v) : float4(0, 0, -1, 1);
    o.k = to_screen(v).z;

    // Lighting, as in render.rs `Setup::light`.
    bool paper = modes.y >= 2;
    bool decal = (t.flags & 256) != 0;
    bool hl = modes.x == t.obj && t.obj != 0;
    float3 c = unpack_rgb(t.color);
    {
        float3 view0 = -fwd_persp.xyz;
        float3 n0 = dot(p.n, p.n) > 0.25 ? p.n : t.normal;
        if (dot(t.normal, view0) < 0) n0 = -n0;
        o.wpos = p.pos;
        o.wn = n0;
        o.base = hl ? float3(c.r * 0.45 + 0.20, c.g * 0.45 + 0.55, c.b * 0.45 + 0.85) : c;
        o.mat = float2(t.shine, decal ? 1 : 0);
    }
    if (paper) {
        o.rgb = decal ? float3(0.3, 0.3, 0.3) : (hl ? float3(0.80, 0.90, 1.0) : float3(1, 1, 1));
        o.lit = float3(1, 0, 1);
        return o;
    }
    float3 view = -fwd_persp.xyz;
    // The corner normal (smooth shading), turned to the side of the face
    // that looks at the viewer.
    float3 n = dot(p.n, p.n) > 0.25 ? p.n : t.normal;
    if (dot(t.normal, view) < 0) n = -n;
    float shade = 0.30 + 0.62 * max(dot(n, key_cx.xyz), 0) + 0.22 * max(dot(n, fill_cy.xyz), 0) + 0.10 * max(dot(n, view), 0);
    float spec = 0;
    if (t.shine > 0) {
        float3 hv = normalize(key_cx.xyz + view);
        spec = t.shine * pow(max(dot(n, hv), 0), 28);
    }
    if (hl) c = float3(c.r * 0.45 + 0.20, c.g * 0.45 + 0.55, c.b * 0.45 + 0.85);
    o.rgb = c * shade + spec;
    o.lit = float3(shade, spec, 0);
    return o;
}

// The board texture colour at uv, from the sharper patch where there is one.
// Returns alpha < 0.5 where the board has no material (outside, holes).
float4 board_colour(uint tex, float2 uv) {
    float4 rect = tex == 1 ? det0 : det1;
    bool on = (tex == 1 ? misc.x : misc.y) > 0.5;
    float2 m = tex == 1 ? det_margin.xy : det_margin.zw;
    float4 c;
    float2 d = (uv - rect.xy) / (rect.zw - rect.xy);
    if (on && all(d > m) && all(d < 1 - m)) {
        c = tex == 1 ? dtex0.Sample(smp, d) : dtex1.Sample(smp, d);
    } else {
        c = tex == 1 ? tex0.Sample(smp, uv) : tex1.Sample(smp, uv);
    }
    // Stored with premultiplied colour, so smaller copies average by coverage.
    if (c.a >= 0.498) c.rgb /= c.a;
    return c;
}

struct SurfTargets {
    float4 color : SV_Target0;
    uint id : SV_Target1;
    float k : SV_Target2;
};

SurfTargets surface_colour(SurfOut i) {
    SurfTargets o;
    float3 rgb = i.rgb;
    if (i.tex != 0) {
        float4 c = board_colour(i.tex, i.uv);
        if (c.a < 0.498) discard;
        if (i.lit.z > 0.5) {
            float l = 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
            float g = 0.84 + 0.16 * l;
            rgb = float3(g, g, g);
        } else {
            rgb = c.rgb * i.lit.x + i.lit.y;
        }
    }
    o.color = float4(saturate(rgb), 1);
    o.id = i.obj;
    o.k = i.k;
    return o;
}

SurfTargets ps_surface(SurfOut i) {
    return surface_colour(i);
}

// See-through parts: only in front of the solid picture; the opacity goes in alpha.
SurfTargets ps_ghost(SurfOut i) {
    float ks = solid_k.Load(int3(i.pos.xy, 0));
    if (i.k <= ks) discard;
    SurfTargets o = surface_colour(i);
    o.color.a = i.alpha;
    return o;
}

// ---------------------------------------------------------------- realistic look

static const float PI = 3.14159265;

// Shadow map pass: depth seen from the fixed key light.
float4 vs_shadow(uint vid : SV_VertexID) : SV_Position {
    TriInfo t = tris[vid / 3];
    VertP p = verts[vid];
    if (alpha_of(t.obj) < SOLID) return float4(0, 0, -1, 1);
    float3 d = p.pos - sh_c.xyz;
    return float4(dot(d, sh_r.xyz) * sh_r.w, dot(d, sh_u.xyz) * sh_r.w, 0.5 - dot(d, sh_f.xyz) * sh_f.w, 1);
}

// How much of the key light reaches a point (0..1), softened over 3x3 texels.
float key_visibility(float3 wp, float3 n) {
    float texel_world = 2.0 * sh_u.w / sh_r.w;
    float3 d = wp + n * texel_world * 1.5 - sh_c.xyz;
    float2 uv = float2(dot(d, sh_r.xyz) * sh_r.w * 0.5 + 0.5, 0.5 - dot(d, sh_u.xyz) * sh_r.w * 0.5);
    float z = 0.5 - dot(d, sh_f.xyz) * sh_f.w + 0.0004;
    if (any(uv < 0) || any(uv > 1)) return 1;
    float lit = 0;
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++)
            lit += shadow_map.SampleCmpLevelZero(shadow_smp, uv + float2(x, y) * sh_u.w, z);
    return lit / 9;
}

// The studio: a bright sky fading to a grey horizon and a dark floor, with
// two soft boxes (one behind the key light) that shiny metal reflects.
// The studio's sky and floor alone (soft light from all around).
float3 sky(float3 dir) {
    float up = dir.z * sh_c.w;
    float3 horizon = float3(0.50, 0.52, 0.56);
    float3 c = up >= 0 ? lerp(horizon, float3(0.95, 0.96, 1.0), saturate(up)) : lerp(horizon * 0.8, float3(0.12, 0.12, 0.13), saturate(-up * 2.5));
    // Outdoors: a bluer sky above, warmer ground below.
    c = lerp(c, c * (up >= 0 ? float3(0.62, 0.80, 1.20) : float3(1.05, 0.95, 0.80)), env.z);
    return c * env.x;
}

float3 studio(float3 dir, float rough) {
    float3 c = sky(dir);
    dir.z *= sh_c.w;
    float w = 0.015 + rough * rough * 0.9;
    float3 key = real_light.xyz;
    key.z *= sh_c.w;
    float3 s2 = normalize(float3(0.70, -0.40, 0.58));
    float fade = 1 - rough * 0.7;
    // The key light as shiny things see it: larger for a soft box, a small
    // bright disc for the sun.
    float wk = w + max(0, light_col.w - 0.06) * 0.8;
    c += 5.0 / 3.2 * light_col.rgb * fade * smoothstep(1 - wk, 1 - wk * 0.25, dot(dir, key));
    c += 2.5 * env.y * fade * smoothstep(1 - w, 1 - w * 0.25, dot(dir, s2));
    // A strip light all round, low over the horizon: the bright rim that
    // sloping solder fillets and bent leads catch.
    float up = dir.z;
    float soft = 0.03 + rough * 0.35;
    c += 2.2 * env.y * fade * smoothstep(0.16 - soft, 0.16, up) * (1 - smoothstep(0.30, 0.30 + soft, up));
    return c;
}

float3 tonemap(float3 x) {
    // Filmic curve (ACES fit), then back to the screen's gamma.
    x *= 0.85;
    float3 m = saturate((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
    return pow(m, 1.0 / 2.2);
}

// Physically based shading: GGX highlights, Fresnel, studio reflections and
// the key light's shadow. Colours come in the screen's gamma.
float3 shade_real(float3 albedo_srgb, float metal, float rough, float3 wp, float3 n) {
    float3 albedo = pow(saturate(albedo_srgb), 2.2);
    float3 V = fwd_persp.w > 0.5 ? normalize(eye_focal.xyz - wp) : -fwd_persp.xyz;
    n = normalize(n);
    float NdotV = max(dot(n, V), 1e-3);
    float3 L = real_light.xyz;
    float NdotL = saturate(dot(n, L));
    float vis = NdotL > 0 ? key_visibility(wp, n) : 0;
    float3 H = normalize(L + V);
    float a = max(rough * rough, 0.002);
    float a2 = a * a;
    float NdotH = saturate(dot(n, H));
    float dn = NdotH * NdotH * (a2 - 1) + 1;
    float D = a2 / (PI * dn * dn);
    float k = (rough + 1) * (rough + 1) / 8;
    float G = (NdotL / (NdotL * (1 - k) + k)) * (NdotV / (NdotV * (1 - k) + k));
    float3 F0 = lerp(float3(0.04, 0.04, 0.04), albedo, metal);
    float3 F = F0 + (1 - F0) * pow(1 - saturate(dot(V, H)), 5);
    float3 KEY = light_col.rgb;
    float3 spec = D * F * G / (4 * NdotL * NdotV + 1e-4) * NdotL * vis * KEY;
    float3 diff = (1 - F) * (1 - metal) * albedo / PI * NdotL * vis * KEY;
    // Light from the whole studio: diffuse from the sky round the normal,
    // and its reflection (sharper the smoother the surface).
    float3 amb = (1 - metal) * albedo * sky(n) * 0.8;
    float3 Fr = F0 + (max(float3(1 - rough, 1 - rough, 1 - rough), F0) - F0) * pow(1 - NdotV, 5);
    // Non-metals (mask, plastic) reflect far less, the rougher the less.
    float3 refl = studio(reflect(-V, n), rough) * Fr * lerp(0.5 * (1 - rough), 1.0, metal);
    // A little light from the viewer's side, so nothing turns pitch black.
    float3 fill = (1 - metal) * albedo * saturate(dot(n, fill_cy.xyz)) * 0.25;
    return tonemap(diff + spec + amb + refl + fill);
}

bool gold_like(float3 c) { return c.r > 0.55 && c.g > 0.40 && c.b < 0.50 && c.r > c.b + 0.25; }

SurfTargets surface_real(SurfOut i) {
    SurfTargets o;
    o.id = i.obj;
    o.k = i.k;
    float3 albedo = i.base;
    float metal = 0, rough = 0.5;
    if (i.tex != 0) {
        float4 c = board_colour(i.tex, i.uv);
        if (c.a < 0.498) discard;
        albedo = c.rgb;
        float lum = dot(c.rgb, float3(0.3, 0.59, 0.11));
        float sat = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
        if (gold_like(c.rgb) || (sat < 0.12 && lum > 0.45 && lum < 0.82)) { metal = 1; rough = 0.32; }
        else if (lum > 0.82) { rough = 0.75; }      // silkscreen
        else { rough = 0.42; }                      // glossy solder mask
    } else if (i.mat.y > 0.5) {
        rough = 0.8;                                // printing
    } else {
        float shine = i.mat.x;
        float lum = dot(albedo, float3(0.3, 0.59, 0.11));
        float sat = max(albedo.r, max(albedo.g, albedo.b)) - min(albedo.r, min(albedo.g, albedo.b));
        bool metallic = shine >= 0.3 && (gold_like(albedo) || (sat < 0.15 && lum > 0.4 && lum < 0.9));
        if (metallic) { metal = 1; rough = shine >= 0.65 ? 0.07 : 0.30; }
        else { rough = shine >= 0.3 ? 0.5 : 0.7; }
    }
    o.color = float4(shade_real(albedo, metal, rough, i.wpos, i.wn), 1);
    return o;
}

SurfTargets ps_surface_real(SurfOut i) {
    return surface_real(i);
}

SurfTargets ps_ghost_real(SurfOut i) {
    float ks = solid_k.Load(int3(i.pos.xy, 0));
    if (i.k <= ks) discard;
    SurfTargets o = surface_real(i);
    o.color.a = i.alpha;
    return o;
}

// ---------------------------------------------------------------- full-screen passes

float4 vs_full(uint vid : SV_VertexID) : SV_Position {
    float2 p = float2((vid << 1) & 2, vid & 2);
    return float4(p * float2(2, -2) + float2(-1, 1), 0, 1);
}

// Background gradient; no object, no depth.
SurfTargets ps_background(float4 pos : SV_Position) {
    SurfTargets o;
    float t = (pos.y - 0.5) / max(size.y - 1, 1);
    o.color = float4(lerp(bg_top.rgb, bg_bottom.rgb, t), 1);
    o.id = NONE;
    o.k = asfloat(0xff800000); // minus infinity: nothing here
    return o;
}

struct Composite {
    float4 color : SV_Target0;
    uint id : SV_Target1;
};

// See-through parts blended over the solid picture by their opacity.
Composite ps_composite(float4 pos : SV_Position) {
    Composite o;
    int3 p = int3(pos.xy, 0);
    float4 s = src_color.Load(p);
    uint sid = src_ids.Load(p);
    float4 g = ghost_color.Load(p);
    uint gid = ghost_ids.Load(p);
    o.color = s;
    o.id = sid;
    if (gid != NONE) {
        o.color = float4(lerp(s.rgb, g.rgb, g.a), 1);
        if (g.a >= 0.5) o.id = gid;
    }
    return o;
}

// The final picture: average each supersampled block; ids and depth from its centre.
struct Final {
    float4 color : SV_Target0;
    uint id : SV_Target1;
    float k : SV_Target2;
};

Final ps_downsample(float4 pos : SV_Position) {
    Final o;
    uint ss = modes.w;
    int2 base = int2(pos.xy) * ss;
    float3 acc = 0;
    for (uint y = 0; y < ss; y++)
        for (uint x = 0; x < ss; x++)
            acc += src_color.Load(int3(base + int2(x, y), 0)).rgb;
    o.color = float4(acc / (ss * ss), 1);
    int3 c = int3(base + int2(ss / 2, ss / 2), 0);
    o.id = src_ids.Load(c);
    o.k = solid_k.Load(c);
    return o;
}

// ---------------------------------------------------------------- edge lines

struct LineOut {
    float4 pos : SV_Position;
    noperspective float k : TEXCOORD0;
    nointerpolation float alpha : TEXCOORD1;
};

// Each edge is a thin quad, 4 vertices, built in screen space.
LineOut vs_line(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    LineOut o;
    o.pos = float4(0, 0, -1, 1);
    o.k = 0;
    EdgeInfo e = edges[iid];
    float alpha = alpha_of(e.obj);
    o.alpha = alpha;
    if (alpha <= HIDDEN) return o;
    bool persp = fwd_persp.w > 0.5;
    if (e.hard == 0) {
        // A silhouette: one face looks at us, the other away.
        float3 v = persp ? eye_focal.xyz - (e.a + e.b) * 0.5 : -fwd_persp.xyz;
        if (dot(e.n1, v) * dot(e.n2, v) > 0) return o;
    }
    float3 pa = to_view(e.a);
    float3 pb = to_view(e.b);
    float nearz = up_near.w;
    if (persp) {
        if (pa.z < nearz && pb.z < nearz) return o;
        if (pa.z < nearz) pa = pa + (pb - pa) * ((nearz - pa.z) / (pb.z - pa.z));
        else if (pb.z < nearz) pb = pb + (pa - pb) * ((nearz - pb.z) / (pa.z - pb.z));
    }
    float3 sa = to_screen(pa);
    float3 sb = to_screen(pb);
    float2 d = sb.xy - sa.xy;
    float len = length(d);
    float2 dir = len > 1e-4 ? d / len : float2(1, 0);
    float2 nrm = float2(-dir.y, dir.x);
    float hw = misc.w;
    bool end = (vid & 1) != 0;
    float side = (vid & 2) != 0 ? 1.0 : -1.0;
    float2 s = (end ? sb.xy + dir * hw : sa.xy - dir * hw) + nrm * side * hw;
    o.k = end ? sb.z : sa.z;
    o.pos = float4(s.x / size.x * 2 - 1, 1 - s.y / size.y * 2, 0.5, 1);
    return o;
}

float4 ps_line(LineOut i) : SV_Target0 {
    // Hidden behind a surface (beyond a small tolerance)? Wireframe shows all.
    if (modes.y != 3) {
        float ks = solid_k.Load(int3(i.pos.xy, 0));
        if (ks > -1e30) {
            float tol = fwd_persp.w > 0.5 ? misc.z * ks * ks : misc.z;
            if (i.k < ks - tol) discard;
        }
    }
    // The software renderer stamps lines in overlapping steps, so a faded
    // part's edges build up to nearly solid ink; match that look.
    float a = i.alpha >= SOLID ? 1.0 : 1.0 - pow(1.0 - i.alpha, 4.0);
    return float4(ink.rgb, a);
}

// The picture path-traced with ray-tracing hardware, in place of the colour.
float4 ps_hw_color(float4 pos : SV_Position) : SV_Target0 {
    return float4(hw_color.Load(int3(pos.xy, 0)).rgb, 1);
}
