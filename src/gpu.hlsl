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
SamplerState smp : register(s0);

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
