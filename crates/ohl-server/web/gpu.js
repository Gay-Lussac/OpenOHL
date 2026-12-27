// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// WebGPU renderer of the 3D view: coloured line segments and the terrain
// (background.js) with a depth buffer. `OhlGpu.create(canvas)` resolves to null when the browser
// has no WebGPU (the page then draws with Canvas2D).
"use strict";

const OhlGpu = (() => {
  const SHADER = `
struct U { m: mat4x4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct O { @builtin(position) p: vec4<f32>, @location(0) c: vec3<f32> };
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) c: vec3<f32>) -> O {
  var o: O;
  o.p = u.m * vec4<f32>(p, 1.0);
  o.c = c;
  return o;
}
@fragment fn fs(i: O) -> @location(0) vec4<f32> { return vec4<f32>(i.c, 1.0); }
`;
  // A tile of the terrain: its points from its north-west corner, its
  // picture (premultiplied; clear where there is no photo) over grey, lit.
  const TERRAIN = `
struct U { m: mat4x4<f32> };
struct T { corner: vec2<f32>, size: f32, pad: f32 };
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var<uniform> t: T;
@group(1) @binding(1) var photo: texture_2d<f32>;
@group(1) @binding(2) var smooth_: sampler;
struct O { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) light: f32 };
@vertex fn vs(@location(0) p: vec4<f32>) -> O {
  var o: O;
  o.p = u.m * vec4<f32>(p.xy + t.corner, p.z, 1.0);
  o.uv = vec2<f32>(p.x, -p.y) / t.size;
  o.light = p.w;
  return o;
}
@fragment fn fs(i: O) -> @location(0) vec4<f32> {
  let c = textureSample(photo, smooth_, i.uv);
  let grey = vec3<f32>(0.42, 0.44, 0.42) * i.light;
  return vec4<f32>(c.rgb + (1.0 - c.a) * grey, 1.0);
}
`;

  async function create(canvas) {
    if (!navigator.gpu) return null;
    let adapter;
    try {
      adapter = await navigator.gpu.requestAdapter();
    } catch (e) {
      return null;
    }
    if (!adapter) return null;
    const device = await adapter.requestDevice();
    const context = canvas.getContext("webgpu");
    if (!context) return null;
    const format = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ device, format, alphaMode: "opaque" });
    const module = device.createShaderModule({ code: SHADER });
    const pipeline = device.createRenderPipeline({
      layout: "auto",
      vertex: {
        module,
        entryPoint: "vs",
        buffers: [{
          arrayStride: 24,
          attributes: [
            { shaderLocation: 0, offset: 0, format: "float32x3" },
            { shaderLocation: 1, offset: 12, format: "float32x3" },
          ],
        }],
      },
      fragment: { module, entryPoint: "fs", targets: [{ format }] },
      primitive: { topology: "line-list" },
      depthStencil: { format: "depth24plus", depthWriteEnabled: true, depthCompare: "less" },
    });
    const uniform = device.createBuffer({
      size: 64,
      usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });
    const bindGroup = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries: [{ binding: 0, resource: { buffer: uniform } }],
    });
    const terrain = device.createShaderModule({ code: TERRAIN });
    const ground = device.createRenderPipeline({
      layout: "auto",
      vertex: {
        module: terrain,
        entryPoint: "vs",
        buffers: [{ arrayStride: 16, attributes: [{ shaderLocation: 0, offset: 0, format: "float32x4" }] }],
      },
      fragment: { module: terrain, entryPoint: "fs", targets: [{ format }] },
      primitive: { topology: "triangle-list" },
      // Pushed back a little: a line lying on the ground stays seen.
      depthStencil: {
        format: "depth24plus", depthWriteEnabled: true, depthCompare: "less",
        depthBias: 4, depthBiasSlopeScale: 1,
      },
    });
    const groundView = device.createBindGroup({
      layout: ground.getBindGroupLayout(0),
      entries: [{ binding: 0, resource: { buffer: uniform } }],
    });
    const sampler = device.createSampler({ magFilter: "linear", minFilter: "linear" });
    const texture = (w, h) => device.createTexture({
      size: [w, h],
      format: "rgba8unorm",
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
    });
    const clear = texture(1, 1);
    const buffer = (data, usage) => {
      const b = device.createBuffer({ size: (data.byteLength + 3) & ~3, usage: usage | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(b, 0, data.byteLength & 2 ? new Uint16Array([...data, 0]) : data);
      return b;
    };
    let whole = null; // the triangles of a quarter without gaps
    let vertices = null;
    let count = 0;
    let depth = null;
    let lost = false;
    device.lost.then(() => { lost = true; });

    return {
      get lost() { return lost; },
      // x, y, z, r, g, b per vertex; two vertices per segment.
      setLines(data) {
        if (vertices) vertices.destroy();
        count = data.length / 6;
        vertices = null;
        if (count === 0) return;
        vertices = device.createBuffer({
          size: data.byteLength,
          usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        device.queue.writeBuffer(vertices, 0, data);
      },
      // The triangles every quarter without gaps is drawn with.
      setTriangles(index) {
        whole = { buffer: buffer(index, GPUBufferUsage.INDEX), count: index.length };
      },
      // A tile of the terrain: its four quarters (`v`: x, y, z, light a
      // point; `index`: its triangles where it has gaps), its corner, its
      // size. Clear until it is given a picture.
      mesh(quarters, corner, size) {
        const place = buffer(new Float32Array([corner[0], corner[1], size, 0]), GPUBufferUsage.UNIFORM);
        const own = { group: null, picture: null };
        const bind = (t) => {
          own.group = device.createBindGroup({
            layout: ground.getBindGroupLayout(1),
            entries: [
              { binding: 0, resource: { buffer: place } },
              { binding: 1, resource: t.createView() },
              { binding: 2, resource: sampler },
            ],
          });
        };
        bind(clear);
        const parts = quarters.map((q) => ({
          own,
          points: buffer(q.v, GPUBufferUsage.VERTEX),
          index: q.index && q.index.length ? { buffer: buffer(q.index, GPUBufferUsage.INDEX), count: q.index.length } : null,
          empty: !!q.index && !q.index.length,
        }));
        return {
          quarter: (k) => parts[k],
          dress(canvas) {
            const t = texture(canvas.width, canvas.height);
            device.queue.copyExternalImageToTexture(
              { source: canvas }, { texture: t, premultipliedAlpha: true }, [canvas.width, canvas.height],
            );
            bind(t);
            if (own.picture) own.picture.destroy();
            own.picture = t;
          },
          destroy() {
            for (const p of parts) {
              p.points.destroy();
              if (p.index) p.index.buffer.destroy();
            }
            place.destroy();
            if (own.picture) own.picture.destroy();
          },
        };
      },
      // `matrix`: column-major view-projection (Float32Array of 16);
      // `quarters`: those of the terrain to draw.
      draw(matrix, background, quarters) {
        const w = canvas.width, h = canvas.height;
        if (w === 0 || h === 0) return;
        if (!depth || depth.width !== w || depth.height !== h) {
          if (depth) depth.destroy();
          depth = device.createTexture({
            size: [w, h],
            format: "depth24plus",
            usage: GPUTextureUsage.RENDER_ATTACHMENT,
          });
        }
        device.queue.writeBuffer(uniform, 0, matrix);
        const encoder = device.createCommandEncoder();
        const pass = encoder.beginRenderPass({
          colorAttachments: [{
            view: context.getCurrentTexture().createView(),
            clearValue: background,
            loadOp: "clear",
            storeOp: "store",
          }],
          depthStencilAttachment: {
            view: depth.createView(),
            depthClearValue: 1.0,
            depthLoadOp: "clear",
            depthStoreOp: "store",
          },
        });
        if (whole && quarters && quarters.length) {
          pass.setPipeline(ground);
          pass.setBindGroup(0, groundView);
          for (const q of quarters) {
            if (q.empty) continue;
            const index = q.index || whole;
            pass.setBindGroup(1, q.own.group);
            pass.setVertexBuffer(0, q.points);
            pass.setIndexBuffer(index.buffer, "uint16");
            pass.drawIndexed(index.count);
          }
        }
        if (vertices && count > 0) {
          pass.setPipeline(pipeline);
          pass.setBindGroup(0, bindGroup);
          pass.setVertexBuffer(0, vertices);
          pass.draw(count);
        }
        pass.end();
        device.queue.submit([encoder.finish()]);
      },
    };
  }

  return { create };
})();
