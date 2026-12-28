// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// Ground with a picture laid over it from above (crate::drape). The
// uniforms are those of shader.wgsl.

struct Uniforms {
    view_proj: mat4x4<f32>,
    viewport: vec2<f32>,
    _pad: vec2<f32>,
    clip_origin: vec4<f32>,
    clip_box: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(1) @binding(0)
var picture: texture_2d<f32>;
@group(1) @binding(1)
var smooth_sampler: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_drape(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    // Of the whole patch: the picture's left upper corner in it, the part
    // of the picture across it; how much of the picture is seen (0, 1).
    @location(2) part: vec4<f32>,
    @location(3) at: vec2<f32>,
) -> Out {
    var out: Out;
    out.clip = u.view_proj * vec4<f32>(position, 1.0);
    out.color = vec4<f32>(pow(color.rgb, vec3<f32>(2.2)), part.w);
    out.uv = part.xy + at * part.z;
    return out;
}

@fragment
fn fs_drape(v: Out) -> @location(0) vec4<f32> {
    // (The picture's colours are linear here, and multiplied with its
    // alpha: 0 where it has a gap.)
    let p = textureSample(picture, smooth_sampler, v.uv);
    let much = p.a * v.color.a;
    return vec4<f32>(p.rgb * v.color.a + v.color.rgb * (1.0 - much), 1.0);
}
