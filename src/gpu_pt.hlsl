// KiCad 3Dxplorer: path tracing on the graphics card (realistic look, while
// the view is still). Compiled together with gpu.hlsl (it uses its constants,
// buffers, studio lighting and tone curve).
//
// The acceleration structure is a compressed 8-wide BVH (CWBVH) built by the
// obvhs library. Its traversal below is adapted from the Tray Racing
// benchmark by DGriffin91, with HLSL traversal by Tomasz Stachowiak
// (https://github.com/DGriffin91/tray_racing, MIT or Apache-2.0; see
// licenses/tray_racing-LICENSE-MIT.txt), itself based on Jan van Bergen's
// GPU-Raytracer and on Ylitie et al., "Efficient Incoherent Ray Traversal on
// GPUs Through Compressed Wide BVHs" (2017).

#define F32_MAX 3.402823e38
#define F32_EPSILON 1.1920929e-7

struct PackedBlBvhNode { uint4 data[5]; };
struct PackedTriangle { float v[3]; uint e[3]; };

StructuredBuffer<PackedBlBvhNode> rt_bl_bvh : register(t14);
StructuredBuffer<PackedTriangle> rt_triangles : register(t15);
StructuredBuffer<uint> rt_prim : register(t16);
Texture2D<float4> pt_accum_tex : register(t17);
RWTexture2D<float4> pt_accum : register(u0);

float2 unpack_2x16f_uint(uint u) { return float2(f16tof32(u & 0xffff), f16tof32((u >> 16) & 0xffff)); }
float min4(float a, float b, float c, float d) { return min(min(min(a, b), c), d); }
float max4(float a, float b, float c, float d) { return max(max(max(a, b), c), d); }
uint extract_byte(uint x, uint b) { return (x >> (b * 8)) & 0xffu; }

uint cwbvh_node_intersect(float3 ro, float3 rd, uint oct_inv4, float max_distance, PackedBlBvhNode node) {
    const float3 p = asfloat(node.data[0].xyz);
    const uint e_imask = node.data[0].w;
    const float3 adjusted_ray_dir_inv = float3(asfloat(extract_byte(e_imask, 0) << 23), asfloat(extract_byte(e_imask, 1) << 23), asfloat(extract_byte(e_imask, 2) << 23)) / rd;
    const float3 adjusted_ray_origin = (p - ro) / rd;
    uint hit_mask = 0;
    [unroll] for (int i = 0; i < 2; i++) {
        const uint meta4 = i == 0 ? node.data[1].z : node.data[1].w;
        const uint is_inner4 = (meta4 & (meta4 << 1)) & 0x10101010;
        const uint inner_mask4 = (is_inner4 >> 4) * 0xffu;
        const uint bit_index4 = (meta4 ^ (oct_inv4 & inner_mask4)) & 0x1f1f1f1f;
        const uint child_bits4 = (meta4 >> 5) & 0x07070707;
        const uint q_lo_x = i == 0 ? node.data[2].x : node.data[2].y;
        const uint q_hi_x = i == 0 ? node.data[2].z : node.data[2].w;
        const uint q_lo_y = i == 0 ? node.data[3].x : node.data[3].y;
        const uint q_hi_y = i == 0 ? node.data[3].z : node.data[3].w;
        const uint q_lo_z = i == 0 ? node.data[4].x : node.data[4].y;
        const uint q_hi_z = i == 0 ? node.data[4].z : node.data[4].w;
        const uint x_min = rd.x < 0.0 ? q_hi_x : q_lo_x;
        const uint x_max = rd.x < 0.0 ? q_lo_x : q_hi_x;
        const uint y_min = rd.y < 0.0 ? q_hi_y : q_lo_y;
        const uint y_max = rd.y < 0.0 ? q_lo_y : q_hi_y;
        const uint z_min = rd.z < 0.0 ? q_hi_z : q_lo_z;
        const uint z_max = rd.z < 0.0 ? q_lo_z : q_hi_z;
        [unroll] for (int j = 0; j < 4; j++) {
            float3 tmin3 = float3(float(extract_byte(x_min, j)), float(extract_byte(y_min, j)), float(extract_byte(z_min, j)));
            float3 tmax3 = float3(float(extract_byte(x_max, j)), float(extract_byte(y_max, j)), float(extract_byte(z_max, j)));
            tmin3 = tmin3 * adjusted_ray_dir_inv + adjusted_ray_origin;
            tmax3 = tmax3 * adjusted_ray_dir_inv + adjusted_ray_origin;
            const float tmin = max4(tmin3.x, tmin3.y, tmin3.z, 0.0001);
            const float tmax = min4(tmax3.x, tmax3.y, tmax3.z, max_distance);
            if (tmin <= tmax) hit_mask |= extract_byte(child_bits4, j) << extract_byte(bit_index4, j);
        }
    }
    return hit_mask;
}

uint ray_get_octant_inv4(float3 dir) {
    return (dir.x < 0.0 ? 0 : 0x04040404) | (dir.y < 0.0 ? 0 : 0x02020202) | (dir.z < 0.0 ? 0 : 0x01010101);
}

// Möller–Trumbore on the compressed triangle (base vertex and two f16 edges).
bool intersect_tri(float3 ro, float3 rd, PackedTriangle pt, inout float t) {
    float3 v = float3(pt.v[0], pt.v[1], pt.v[2]);
    float2 ex = unpack_2x16f_uint(pt.e[0]);
    float2 ey = unpack_2x16f_uint(pt.e[1]);
    float2 ez = unpack_2x16f_uint(pt.e[2]);
    float3 te1 = float3(ex.y, ey.y, ez.y);
    float3 te2 = float3(ex.x, ey.x, ez.x);
    float3 e1 = -te1;
    float3 e2 = te2;
    float3 ng = cross(e1, e2);
    float3 c = v - ro;
    float3 r = cross(rd, c);
    float det = dot(ng, rd);
    if (det == 0.0) return false;
    float inv_det = 1.0 / det;
    float u = dot(r, e2) * inv_det;
    float w2 = dot(r, e1) * inv_det;
    float w = 1.0 - u - w2;
    if (u < 0 || w2 < 0 || w < 0) return false;
    float tt = dot(ng, c) * inv_det;
    if (tt >= 0.0 && tt <= t) { t = tt; return true; }
    return false;
}

#define PT_STACK 32

// Nearest hit along the ray closer than t: returns the index into rt_triangles, or -1.
int trace(float3 ro, float3 rd, inout float t) {
    rd = float3(rd.x == 0 ? F32_EPSILON : rd.x, rd.y == 0 ? F32_EPSILON : rd.y, rd.z == 0 ? F32_EPSILON : rd.z);
    uint2 stack[PT_STACK];
    int sp = 0;
    const uint oct_inv4 = ray_get_octant_inv4(rd);
    uint2 current_group = uint2(0, 0x80000000);
    int found = -1;
    [loop] while (true) {
        uint2 triangle_group;
        if (current_group.y & 0xff000000) {
            uint hits_imask = current_group.y;
            uint child_index_offset = firstbithigh(hits_imask);
            uint child_index_base = current_group.x;
            current_group.y &= ~(1u << child_index_offset);
            if (current_group.y & 0xff000000) {
                if (sp < PT_STACK) { stack[sp] = current_group; sp++; }
            }
            uint slot_index = (child_index_offset - 24) ^ (oct_inv4 & 0xff);
            uint relative_index = countbits(hits_imask & ~(0xffffffffu << slot_index));
            PackedBlBvhNode node = rt_bl_bvh[child_index_base + relative_index];
            uint hitmask = cwbvh_node_intersect(ro, rd, oct_inv4, t, node);
            uint imask = extract_byte(node.data[0].w, 3);
            current_group.x = node.data[1].x;
            triangle_group.x = node.data[1].y;
            current_group.y = (hitmask & 0xff000000) | imask;
            triangle_group.y = hitmask & 0x00ffffff;
        } else {
            triangle_group = current_group;
            current_group = uint2(0, 0);
        }
        [loop] while (triangle_group.y != 0) {
            uint local_index = firstbithigh(triangle_group.y);
            triangle_group.y &= ~(1u << local_index);
            uint gi = triangle_group.x + local_index;
            if (intersect_tri(ro, rd, rt_triangles[gi], t)) found = int(gi);
        }
        if ((current_group.y & 0xff000000) == 0) {
            if (sp == 0) break;
            sp--;
            current_group = stack[sp];
        }
    }
    return found;
}

// ---------------------------------------------------------------- random numbers

uint pcg(inout uint s) {
    s = s * 747796405u + 2891336453u;
    uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
float rnd(inout uint s) { return float(pcg(s) >> 8) / 16777216.0; }

float3 tangent_to_world(float3 n, float3 v) {
    float3 up = abs(n.z) < 0.999 ? float3(0, 0, 1) : float3(1, 0, 0);
    float3 tx = normalize(cross(up, n));
    float3 ty = cross(n, tx);
    return tx * v.x + ty * v.y + n * v.z;
}

float3 sample_cosine(float3 n, inout uint s) {
    float u1 = rnd(s), u2 = rnd(s);
    float r = sqrt(u1), phi = 2 * PI * u2;
    return tangent_to_world(n, float3(r * cos(phi), r * sin(phi), sqrt(max(0, 1 - u1))));
}

// A half vector from the GGX distribution of roughness a = rough².
float3 sample_ggx(float3 n, float a, inout uint s) {
    float u1 = rnd(s), u2 = rnd(s);
    float phi = 2 * PI * u2;
    float ct = sqrt((1 - u1) / (1 + (a * a - 1) * u1));
    float st = sqrt(max(0, 1 - ct * ct));
    return tangent_to_world(n, float3(st * cos(phi), st * sin(phi), ct));
}

// ---------------------------------------------------------------- surfaces

struct Hit {
    float3 p;
    float3 n;      // shading normal, towards the ray's origin
    float3 ng;     // geometric normal, same side
    float3 albedo;
    float metal;
    float rough;
    uint obj;
};

// The material at a hit, as in the rasterised realistic look. Returns false
// where there is no material (a hole in the board).
bool surface_at(uint orig, float3 p, float3 rd, out Hit h) {
    h = (Hit)0;
    TriInfo ti = tris[orig];
    VertP a = verts[orig * 3], b = verts[orig * 3 + 1], c = verts[orig * 3 + 2];
    // Barycentric weights from the hit point.
    float3 e1 = b.pos - a.pos, e2 = c.pos - a.pos, ep = p - a.pos;
    float d00 = dot(e1, e1), d01 = dot(e1, e2), d11 = dot(e2, e2), d20 = dot(ep, e1), d21 = dot(ep, e2);
    float den = d00 * d11 - d01 * d01;
    float w1 = den != 0 ? (d11 * d20 - d01 * d21) / den : 0;
    float w2 = den != 0 ? (d00 * d21 - d01 * d20) / den : 0;
    float w0 = 1 - w1 - w2;
    float3 ng = normalize(cross(e1, e2));
    if (dot(ng, rd) > 0) ng = -ng;
    float3 cn = a.n * w0 + b.n * w1 + c.n * w2;
    float3 n = dot(cn, cn) > 0.25 ? normalize(cn) : ng;
    if (dot(n, ng) < 0) n = -n;
    h.p = p;
    h.n = n;
    h.ng = ng;
    h.obj = ti.obj;
    float3 base = unpack_rgb(ti.color);
    if (modes.x == ti.obj && ti.obj != 0) base = float3(base.r * 0.45 + 0.20, base.g * 0.45 + 0.55, base.b * 0.45 + 0.85);
    uint tex = ti.flags & 255;
    bool decal = (ti.flags & 256) != 0;
    h.metal = 0;
    h.rough = 0.5;
    if (tex != 0) {
        float2 uv = a.uv * w0 + b.uv * w1 + c.uv * w2;
        float4 col = tex == 1 ? tex0.SampleLevel(smp, uv, 0) : tex1.SampleLevel(smp, uv, 0);
        if (col.a < 0.498) return false;
        col.rgb /= col.a;
        base = col.rgb;
        float lum = dot(base, float3(0.3, 0.59, 0.11));
        float sat = max(base.r, max(base.g, base.b)) - min(base.r, min(base.g, base.b));
        if (gold_like(base) || (sat < 0.12 && lum > 0.45 && lum < 0.82)) { h.metal = 1; h.rough = 0.32; }
        else if (lum > 0.82) h.rough = 0.75;
        else h.rough = 0.42;
    } else if (decal) {
        h.rough = 0.8;
    } else {
        float lum = dot(base, float3(0.3, 0.59, 0.11));
        float sat = max(base.r, max(base.g, base.b)) - min(base.r, min(base.g, base.b));
        bool metallic = ti.shine >= 0.3 && (gold_like(base) || (sat < 0.15 && lum > 0.4 && lum < 0.9));
        if (metallic) { h.metal = 1; h.rough = ti.shine >= 0.65 ? 0.07 : 0.30; }
        else h.rough = ti.shine >= 0.3 ? 0.5 : 0.7;
    }
    h.albedo = pow(saturate(base), 2.2);
    return true;
}

// Nearest surface the ray really stops at: hidden parts, holes in the board
// and (by chance, by their opacity) see-through parts are passed through.
bool next_surface(float3 ro, float3 rd, float tmax, inout uint s, out Hit h) {
    h = (Hit)0;
    [loop] for (int k = 0; k < 8; k++) {
        float t = tmax;
        int gi = trace(ro, rd, t);
        if (gi < 0) return false;
        uint orig = rt_prim[gi];
        float3 p = ro + rd * t;
        float alpha = alpha_of(tris[orig].obj);
        bool skip = alpha <= HIDDEN || (alpha < SOLID && rnd(s) > alpha);
        if (!skip && surface_at(orig, p, rd, h)) return true;
        float step = t + max(1e-4, t * 1e-5);
        ro = ro + rd * step;
        tmax -= step;
        if (tmax <= 0) return false;
    }
    return false;
}

float3 brdf_eval(Hit h, float3 V, float3 L) {
    float NdotL = dot(h.n, L), NdotV = max(dot(h.n, V), 1e-3);
    if (NdotL <= 0) return 0;
    float3 H = normalize(L + V);
    float a = max(h.rough * h.rough, 0.002), a2 = a * a;
    float NdotH = saturate(dot(h.n, H));
    float dn = NdotH * NdotH * (a2 - 1) + 1;
    float D = a2 / (PI * dn * dn);
    float k = (h.rough + 1) * (h.rough + 1) / 8;
    float G = (NdotL / (NdotL * (1 - k) + k)) * (NdotV / (NdotV * (1 - k) + k));
    float3 F0 = lerp(float3(0.04, 0.04, 0.04), h.albedo, h.metal);
    float3 F = F0 + (1 - F0) * pow(1 - saturate(dot(V, H)), 5);
    return D * F * G / (4 * NdotL * NdotV) + (1 - F) * (1 - h.metal) * h.albedo / PI;
}

// ---------------------------------------------------------------- the path tracer

[numthreads(8, 8, 1)]
void cs_trace(uint3 id : SV_DispatchThreadID) {
    uint w = (uint)size.x, hgt = (uint)size.y;
    if (id.x >= w || id.y >= hgt) return;
    uint s = (id.y * 9781u + id.x * 6271u) ^ (pt0.x * 26699u) ^ 0x9e3779b9u;
    pcg(s);
    float4 acc = 0;
    for (uint sample_i = 0; sample_i < pt0.y; sample_i++) {
        float sx = id.x + rnd(s), sy = id.y + rnd(s);
        float3 ro, rd;
        if (fwd_persp.w > 0.5) {
            ro = eye_focal.xyz;
            rd = normalize(fwd_persp.xyz + right_ortho.xyz * (sx - key_cx.w) / eye_focal.w + up_near.xyz * (fill_cy.w - sy) / eye_focal.w);
        } else {
            rd = fwd_persp.xyz;
            ro = eye_focal.xyz + right_ortho.xyz * (sx - key_cx.w) / right_ortho.w + up_near.xyz * (fill_cy.w - sy) / right_ortho.w - rd * (2.0 / sh_r.w);
        }
        float3 radiance = 0, through = 1;
        bool primary_miss = false;
        float last_rough = 0;
        bool last_specular = true;
        [loop] for (uint bounce = 0; bounce < pt0.z; bounce++) {
            Hit h;
            if (!next_surface(ro, rd, 1e6, s, h)) {
                if (bounce == 0) primary_miss = true;
                else radiance += through * (last_specular ? studio(rd, last_rough * 0.5) : sky(rd));
                break;
            }
            float3 V = -rd;
            // The key light: a small disc, for soft shadows.
            float3 L = normalize(real_light.xyz + tangent_to_world(real_light.xyz, float3((rnd(s) - 0.5) * light_col.w, (rnd(s) - 0.5) * light_col.w, 0)));
            if (dot(h.ng, L) > 0) {
                Hit sh;
                if (!next_surface(h.p + h.ng * 2e-4, L, 1e6, s, sh)) radiance += through * brdf_eval(h, V, L) * saturate(dot(h.n, L)) * light_col.rgb;
            }
            // A little light from the viewer's side, as in the raster look.
            radiance += through * (1 - h.metal) * h.albedo * saturate(dot(h.n, fill_cy.xyz)) * 0.25;
            // Next direction: the glossy lobe or the diffuse one.
            float3 F0 = lerp(float3(0.04, 0.04, 0.04), h.albedo, h.metal);
            float p_spec = h.metal > 0.5 ? 1.0 : lerp(0.08, 0.3, 1 - h.rough);
            float a = max(h.rough * h.rough, 0.002);
            if (rnd(s) < p_spec) {
                float3 H = sample_ggx(h.n, a, s);
                float3 Ld = reflect(-V, H);
                float NdotL = dot(h.n, Ld), NdotV = max(dot(h.n, V), 1e-3);
                if (NdotL <= 0) break;
                float VdotH = saturate(dot(V, H)), NdotH = saturate(dot(h.n, H));
                float k = (h.rough + 1) * (h.rough + 1) / 8;
                float G = (NdotL / (NdotL * (1 - k) + k)) * (NdotV / (NdotV * (1 - k) + k));
                float3 F = F0 + (1 - F0) * pow(1 - VdotH, 5);
                through *= F * G * VdotH / max(NdotH * NdotV, 1e-4) / p_spec;
                // Non-metals reflect less, as in the raster look.
                if (h.metal < 0.5) through *= 0.5 * (1 - h.rough);
                rd = Ld;
                last_specular = true;
                last_rough = h.rough;
            } else {
                rd = sample_cosine(h.n, s);
                through *= (1 - h.metal) * h.albedo / (1 - p_spec);
                last_specular = false;
            }
            ro = h.p + h.ng * 2e-4 * sign(dot(h.ng, rd) + 1e-9);
            // Russian roulette after a few bounces.
            if (bounce >= 2) {
                float q = saturate(max(through.r, max(through.g, through.b)));
                if (rnd(s) > q) break;
                through /= max(q, 1e-3);
            }
        }
        float3 display;
        if (primary_miss) {
            float t = (sy - 0.5) / max(size.y - 1, 1);
            display = lerp(bg_top.rgb, bg_bottom.rgb, saturate(t));
        } else {
            // Very bright rare samples (fireflies) are tamed before the tone curve.
            display = tonemap(min(radiance, 8.0));
        }
        acc += float4(display, 1);
    }
    pt_accum[id.xy] += acc;
}

// The accumulated picture, averaged.
float4 ps_pt_resolve(float4 pos : SV_Position) : SV_Target0 {
    float4 a = pt_accum_tex.Load(int3(pos.xy, 0));
    return float4(a.rgb / max(a.w, 1), 1);
}
