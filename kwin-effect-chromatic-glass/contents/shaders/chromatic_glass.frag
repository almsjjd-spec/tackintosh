// SPDX-License-Identifier: GPL-3.0-or-later
//
// KWin 6 chromatic glass fragment shader.
//
// Samples the blurred/refracted background behind Tackintosh glass surfaces
// (tackmenu, dock, Control Center, Spotlight, notifications, Launchpad) and
// adds radial edge UV refraction plus opposing red/blue channel separation
// weighted toward the rounded glass edges.

#version 140

uniform sampler2D sampler;
uniform vec2 u_surfaceSize;
uniform float u_refractionStrength;
uniform float u_chromaticStrength;
uniform float u_radius;

in vec2 texcoord;

out vec4 fragColor;

vec2 safeNormalize(vec2 v)
{
    float len = length(v);
    return len > 0.0001 ? v / len : vec2(0.0);
}

void main()
{
    vec2 base_uv = texcoord;
    vec2 resolution = max(u_surfaceSize, vec2(1.0));

    // Rounded-rectangle signed distance (normalized UV space) so dispersion
    // is concentrated along the curved glass rim and fades in the centre.
    vec2 p = (base_uv - 0.5) * resolution;
    float radius = max(u_radius, 1.0);
    vec2 halfSize = max(resolution * 0.5 - radius, vec2(0.0));
    vec2 q = abs(p) - halfSize;
    float dist = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;

    // 0 in the interior, 1 at/outside the rounded edge.
    float edge = smoothstep(-radius * 0.9, 0.0, dist);

    // Radial direction from the centre of the glass surface.
    vec2 radial = safeNormalize(p / max(resolution * 0.5, vec2(1.0)));
    float rimCurve = edge * (0.55 + 0.45 * smoothstep(0.0, radius, abs(dist)));
    vec2 refraction = radial * rimCurve * u_refractionStrength * 0.012;

    // Radial edge UV refraction, then RGB channel separation weighted toward
    // the rounded glass edges: red sampled at uv + r_offset, green at uv,
    // blue sampled at uv - b_offset.
    vec2 uv = base_uv + refraction;
    vec2 r_offset = radial * rimCurve * u_chromaticStrength * 0.0035;
    vec2 b_offset = radial * rimCurve * u_chromaticStrength * 0.0035;

    vec4 centre = texture(sampler, clamp(uv, 0.0, 1.0));
    float r = texture(sampler, clamp(uv + r_offset, 0.0, 1.0)).r;
    float g = centre.g;
    float b = texture(sampler, clamp(uv - b_offset, 0.0, 1.0)).b;

    // Keep the refracted centre and blend the dispersed channels toward edges.
    vec3 rgb = mix(centre.rgb, vec3(r, g, b), clamp(edge * 1.15, 0.0, 1.0));
    fragColor = vec4(rgb, centre.a);
}
