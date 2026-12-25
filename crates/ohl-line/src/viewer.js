// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file of OpenOHL.

// The drawing code of the 3D page that `ohl line --html` writes (export.rs
// puts it into the page as it is). Plain WebGL 2, no library: the page asks
// nothing of any server, and its Content-Security-Policy would not let it.
// (No web address in this file, therefore: a test looks.)
//
// The data (the element `data`, in metres): x east, y north, z up, from the
// line's first structure.
"use strict";
(() => {
  const BACKGROUND = [0x10 / 255, 0x15 / 255, 0x1c / 255];
  const STRUCTURE = "#9aa7b4";
  const INSULATOR = "#6fd3ff";
  const SLACK = "#ff4fd8"; // a V-string's leg without tension
  const LINE_WIDTH = 1.25; // of the lines, in pixels of the page
  const MARKER_RADIUS = 2; // m
  const HALF_ANGLE = Math.tan((25 * Math.PI) / 180); // half the angle of view

  const element = id => document.getElementById(id);
  const data = JSON.parse(element("data").textContent);

  // ---- The words beside the picture (there without WebGL too).

  element("counts").textContent =
    `${data.structures.length} structures, ${data.wires.length} spans and jumpers`;
  for (const [label, color] of data.legend) {
    const item = document.createElement("span");
    const stroke = document.createElement("i");
    stroke.style.background = color;
    item.append(stroke, label);
    element("legend").append(item);
  }
  for (const [, label] of data.markers) {
    const item = document.createElement("div");
    item.textContent = "⚠ " + label;
    element("markers").append(item);
  }

  const canvas = element("view");
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: false });
  if (!gl) {
    canvas.hidden = true;
    element("controls").hidden = true;
    element("none").hidden = false;
    return;
  }

  // ---- What is drawn, as arrays for the graphics card.

  // A colour as CSS writes it → its bytes; one that does not read: white.
  // (Read back as a text, not as a pixel: browsers that hide who the reader
  // is change the pixels.)
  const known = new Map();
  const pen = document.createElement("canvas").getContext("2d");
  const bytesOf = color => {
    if (!known.has(color)) {
      pen.fillStyle = "#ffffff";
      pen.fillStyle = color;
      const text = pen.fillStyle;
      const parts = text.startsWith("#") ? text.match(/[0-9a-f]{2}/g) : text.match(/[\d.]+/g);
      const base = text.startsWith("#") ? 16 : 10;
      known.set(color, [...parts.slice(0, 3).map(v => parseInt(v, base)), 255]);
    }
    return known.get(color);
  };

  // Every line is a list of points and a colour.
  const polylines = [];
  for (const s of data.structures) {
    if (s.sticks.length) for (const m of s.sticks) polylines.push([m, STRUCTURE]);
    else polylines.push([[s.base, s.top], STRUCTURE]);
  }
  for (const [top, clamp, slack] of data.insulators) {
    polylines.push([[top, clamp], slack ? SLACK : INSULATOR]);
  }
  for (const w of data.wires) polylines.push([w.p, w.c]);

  // The box around everything.
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  const reach = (x, y, z, r) => {
    const p = [x, y, z];
    for (let k = 0; k < 3; k++) {
      low[k] = Math.min(low[k], p[k] - r);
      high[k] = Math.max(high[k], p[k] + r);
    }
  };

  // Lines: per piece its two ends and its colour, 28 bytes.
  const PIECE = 28;
  const pieces = polylines.reduce((n, [p]) => n + Math.max(0, p.length - 1), 0);
  const lineBytes = new ArrayBuffer(pieces * PIECE);
  {
    const ends = new Float32Array(lineBytes);
    const colors = new Uint8Array(lineBytes);
    let at = 0;
    for (const [points, color] of polylines) {
      const c = bytesOf(color);
      points.forEach((p, k) => {
        reach(p[0], p[1], p[2], 0);
        if (k === 0) return;
        ends.set(points[k - 1], (at * PIECE) / 4);
        ends.set(p, (at * PIECE) / 4 + 3);
        colors.set(c, at * PIECE + 24);
        at++;
      });
    }
  }

  // The ground: its points, and three numbers of points per triangle (32
  // bits each: there may be far more than 65 535 points).
  const groundPoints = new Float32Array(data.ground.p);
  const groundTriangles = new Uint32Array(data.ground.t);
  if (groundTriangles.length) {
    for (let k = 0; k + 2 < groundPoints.length; k += 3) {
      reach(groundPoints[k], groundPoints[k + 1], groundPoints[k + 2], 0);
    }
  }

  // Markers: one ball, drawn at every marked point.
  const markers = new Float32Array(data.markers.length * 3);
  data.markers.forEach(([p], k) => {
    markers.set(p, 3 * k);
    reach(p[0], p[1], p[2], MARKER_RADIUS);
  });
  const ball = [];
  {
    const [ROUND, UP] = [16, 12];
    const on = (i, j) => {
      const [a, b] = [(2 * Math.PI * i) / ROUND, (Math.PI * j) / UP];
      const r = MARKER_RADIUS;
      return [r * Math.sin(b) * Math.cos(a), r * Math.sin(b) * Math.sin(a), r * Math.cos(b)];
    };
    for (let i = 0; i < ROUND; i++) {
      for (let j = 0; j < UP; j++) {
        const [a, b, c, d] = [on(i, j), on(i + 1, j), on(i, j + 1), on(i + 1, j + 1)];
        ball.push(...a, ...c, ...b, ...b, ...c, ...d);
      }
    }
  }

  if (low[0] > high[0]) reach(0, 0, 0, 50); // nothing in the line
  const center = low.map((l, k) => (l + high[k]) / 2);
  const size = Math.max(1, Math.hypot(...low.map((l, k) => high[k] - l)));

  // ---- The programs of the graphics card.

  // A point is taken from the eye before it is turned, and the eye is given
  // in two parts (`eye_high`, `eye_low`): both differences are small, so
  // nothing trembles close up, however far from the first structure.
  const PLACE = `#version 300 es
    precision highp float;
    uniform mat4 turn;       // from the eye's place to the screen
    uniform vec3 eye_high, eye_low;
    uniform float stretch;   // the vertical exaggeration
    vec3 from_eye(vec3 p) { return ((p - eye_high) - eye_low) * vec3(1, 1, stretch); }`;

  // A line's piece is a rectangle as wide on the screen as asked: the lines
  // of WebGL are one pixel of the screen, hardly seen on a fine one.
  const LINE_CORNERS = `${PLACE}
    uniform vec2 half_screen; // in pixels of the screen
    uniform float width;      // likewise
    layout(location = 0) in vec3 start;
    layout(location = 1) in vec3 end;
    layout(location = 2) in vec4 color;
    out vec4 ink;
    void main() {
      ink = color;
      vec4 a = turn * vec4(from_eye(start), 1);
      vec4 b = turn * vec4(from_eye(end), 1);
      // What is behind the nearest plane drawn is cut off.
      float da = a.z + a.w, db = b.z + b.w;
      if (da <= 0.0 && db <= 0.0) { gl_Position = vec4(0, 0, 2, 1); return; }
      if (da < 0.0) a = mix(a, b, da / (da - db));
      else if (db < 0.0) b = mix(b, a, db / (db - da));
      vec2 along = (b.xy / b.w - a.xy / a.w) * half_screen;
      along = length(along) > 1e-6 ? normalize(along) : vec2(1, 0);
      vec4 p = (gl_VertexID & 1) == 0 ? a : b;
      float side = (gl_VertexID & 2) == 0 ? -0.5 : 0.5;
      p.xy += vec2(-along.y, along.x) * side * width / half_screen * p.w;
      gl_Position = p;
    }`;
  const LINE_INK = `#version 300 es
    precision mediump float;
    in vec4 ink;
    out vec4 result;
    void main() { result = vec4(ink.rgb, 1); }`;

  const GROUND_CORNERS = `${PLACE}
    layout(location = 0) in vec3 point;
    out vec3 seen;
    void main() {
      seen = from_eye(point);
      gl_Position = turn * vec4(seen, 1);
    }`;
  // Each triangle of one shade, by its slope: light from the sky and from
  // the ground, and a sun in the south-east, 55 degrees up. The sums are of
  // light (linear), the screen takes sRGB.
  const GROUND_INK = `#version 300 es
    precision highp float;
    in vec3 seen;
    out vec4 result;
    const vec3 GRASS = vec3(0.0782, 0.1470, 0.0595);  // #4f6b45, linear
    const vec3 SKY = vec3(0.7379, 0.7913, 0.8550);    // #dfe6ee
    const vec3 EARTH = vec3(0.0144, 0.0232, 0.0144);  // #202a20
    const vec3 SUN = vec3(0.40825, -0.40825, 0.81650);
    void main() {
      vec3 n = normalize(cross(dFdx(seen), dFdy(seen)));
      if (dot(n, seen) > 0.0) n = -n; // the side that is looked at
      vec3 light = 1.6 * mix(EARTH, SKY, 0.5 * n.z + 0.5) + 1.2 * max(dot(n, SUN), 0.0);
      vec3 c = GRASS * light / 3.14159265;
      result = vec4(mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, 12.92 * c,
                        vec3(lessThan(c, vec3(0.0031308)))), 1);
    }`;

  const MARKER_CORNERS = `${PLACE}
    layout(location = 0) in vec3 corner;
    layout(location = 1) in vec3 marked;
    void main() { gl_Position = turn * vec4(from_eye(marked) + corner * vec3(1, 1, stretch), 1); }`;
  const MARKER_INK = `#version 300 es
    precision mediump float;
    out vec4 result;
    void main() { result = vec4(1.0, 0.188, 0.188, 1); }`;

  const program = (corners, ink) => {
    const p = gl.createProgram();
    for (const [kind, text] of [
      [gl.VERTEX_SHADER, corners],
      [gl.FRAGMENT_SHADER, ink],
    ]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(p, shader);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) {
      const said = gl.getAttachedShaders(p).map(s => gl.getShaderInfoLog(s));
      throw new Error([gl.getProgramInfoLog(p), ...said].join("\n"));
    }
    const at = {};
    for (const name of ["turn", "eye_high", "eye_low", "stretch", "half_screen", "width"]) {
      at[name] = gl.getUniformLocation(p, name);
    }
    return { p, at };
  };

  // A buffer's numbers as inputs of a program: [place, how many, kind,
  // first byte]; `each`: one per piece or marker, not one per corner.
  const inputs = (bytes, stride, each, list) => {
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, bytes, gl.STATIC_DRAW);
    for (const [place, count, kind, first] of list) {
      gl.enableVertexAttribArray(place);
      gl.vertexAttribPointer(place, count, kind, kind === gl.UNSIGNED_BYTE, stride, first);
      gl.vertexAttribDivisor(place, each ? 1 : 0);
    }
  };

  // Each layer: its program, its inputs, and the call that draws it.
  let layers = [];
  const build = () => {
    layers = [];
    const layer = (corners, ink, fill, draw) => {
      const shape = gl.createVertexArray();
      gl.bindVertexArray(shape);
      fill();
      gl.bindVertexArray(null);
      layers.push({ ...program(corners, ink), shape, draw });
    };
    if (groundTriangles.length) {
      layer(
        GROUND_CORNERS,
        GROUND_INK,
        () => {
          inputs(groundPoints, 12, false, [[0, 3, gl.FLOAT, 0]]);
          gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
          gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, groundTriangles, gl.STATIC_DRAW);
        },
        () => gl.drawElements(gl.TRIANGLES, groundTriangles.length, gl.UNSIGNED_INT, 0),
      );
    }
    if (pieces) {
      layer(
        LINE_CORNERS,
        LINE_INK,
        () =>
          inputs(lineBytes, PIECE, true, [
            [0, 3, gl.FLOAT, 0],
            [1, 3, gl.FLOAT, 12],
            [2, 4, gl.UNSIGNED_BYTE, 24],
          ]),
        () => gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, pieces),
      );
    }
    if (markers.length) {
      layer(
        MARKER_CORNERS,
        MARKER_INK,
        () => {
          inputs(new Float32Array(ball), 12, false, [[0, 3, gl.FLOAT, 0]]);
          inputs(markers, 12, true, [[1, 3, gl.FLOAT, 0]]);
        },
        () => gl.drawArraysInstanced(gl.TRIANGLES, 0, ball.length / 3, markers.length / 3),
      );
    }
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(...BACKGROUND, 1);
  };

  // ---- The camera: it looks at `target` from `distance` away, `around` the
  // vertical and `down` from it (angles).

  const target = [...center];
  let [around, down, distance] = [0, 0, 1];
  let stretch = 1;
  {
    // First across the line: from the side of its direction in plan (that
    // of its structures), the southern or eastern one, a little turned and from above.
    const at = data.structures.map(s => s.base);
    const mean = k => at.reduce((sum, p) => sum + p[k], 0) / Math.max(1, at.length);
    const [mx, my] = [mean(0), mean(1)];
    let [xx, xy, yy] = [0, 0, 0];
    for (const p of at) {
      xx += (p[0] - mx) ** 2;
      xy += (p[0] - mx) * (p[1] - my);
      yy += (p[1] - my) ** 2;
    }
    const line = 0.5 * Math.atan2(2 * xy, xx - yy); // −90° to 90° from the east
    around = line + Math.atan2(-0.75, 0.35);
    down = Math.acos(0.45 / Math.hypot(0.35, 0.45, 0.75));
    // (A window higher than wide sees less to the sides: from further away.)
    distance =
      size * Math.hypot(0.35, 0.45, 0.75) *
      Math.max(1, canvas.clientHeight / Math.max(1, canvas.clientWidth));
  }

  // The camera's directions: to its right, up its picture, and ahead.
  const directions = () => {
    const [sa, ca, sd, cd] = [Math.sin(around), Math.cos(around), Math.sin(down), Math.cos(down)];
    return { right: [-sa, ca, 0], up: [-cd * ca, -cd * sa, sd], ahead: [-sd * ca, -sd * sa, -cd] };
  };

  let asked = false;
  const draw = () => {
    asked = false;
    if (gl.isContextLost()) return;
    // As many pixels as the screen has there.
    const fine = window.devicePixelRatio || 1;
    const [w, h] = [canvas.clientWidth, canvas.clientHeight].map(v => Math.max(1, Math.round(v * fine)));
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    const { right, up, ahead } = directions();
    const eye = target.map((t, k) => t - distance * ahead[k]);
    // From a five-hundredth of the distance to beyond everything there is.
    const near = Math.max(0.05, distance / 500);
    const far = near + 1 + size * stretch + Math.hypot(...eye.map((e, k) => e - center[k]));
    const [x, y] = [h / w / HALF_ANGLE, 1 / HALF_ANGLE];
    const [z, z0] = [(far + near) / (far - near), (-2 * far * near) / (far - near)];
    const turn = [0, 1, 2].flatMap(k => [x * right[k], y * up[k], z * ahead[k], ahead[k]]);
    turn.push(0, 0, z0, 0);
    // The heights are stretched about the middle one: the eye's is taken
    // back to where it is among the heights as they are.
    eye[2] = center[2] + (eye[2] - center[2]) / stretch;
    const eyeHigh = eye.map(Math.fround);
    const eyeLow = eye.map((e, k) => e - eyeHigh[k]);

    for (const { p, at, shape, draw: call } of layers) {
      gl.useProgram(p);
      gl.uniformMatrix4fv(at.turn, false, turn);
      gl.uniform3fv(at.eye_high, eyeHigh);
      gl.uniform3fv(at.eye_low, eyeLow);
      gl.uniform1f(at.stretch, stretch);
      gl.uniform2f(at.half_screen, w / 2, h / 2);
      gl.uniform1f(at.width, Math.max(1, LINE_WIDTH * fine));
      gl.bindVertexArray(shape);
      call();
    }
    gl.bindVertexArray(null);
  };
  // Drawn when something changed, once per picture of the screen.
  const redraw = () => {
    if (!asked) requestAnimationFrame(draw);
    asked = true;
  };

  // ---- Mouse and fingers.

  const rotate = (dx, dy) => {
    const turnBy = (2 * Math.PI) / canvas.clientHeight;
    around -= dx * turnBy;
    down = Math.min(Math.PI - 1e-4, Math.max(1e-4, down - dy * turnBy));
    redraw();
  };
  const pan = (dx, dy) => {
    const { right, up } = directions();
    const metres = (2 * distance * HALF_ANGLE) / canvas.clientHeight; // per pixel, at the target
    for (let k = 0; k < 3; k++) target[k] += metres * (dy * up[k] - dx * right[k]);
    redraw();
  };
  const zoom = factor => {
    distance = Math.min(100 * size, Math.max(0.2, distance * factor));
    redraw();
  };

  // The buttons and fingers down: where each was last.
  const held = new Map();
  const spread = () => {
    const [a, b] = [...held.values()];
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, d: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)) };
  };
  canvas.addEventListener("pointerdown", e => {
    if (e.pointerType === "touch" && held.size === 2) return;
    canvas.setPointerCapture(e.pointerId);
    // Right-drag, or a key held with the left one (a mouse of one button).
    const button = e.button === 0 && (e.ctrlKey || e.metaKey || e.shiftKey) ? 2 : e.button;
    held.set(e.pointerId, { x: e.clientX, y: e.clientY, button });
  });
  canvas.addEventListener("pointermove", e => {
    const last = held.get(e.pointerId);
    if (!last) return;
    const [dx, dy] = [e.clientX - last.x, e.clientY - last.y];
    const before = held.size === 2 && spread();
    [last.x, last.y] = [e.clientX, e.clientY];
    if (before) {
      const now = spread();
      pan(now.x - before.x, now.y - before.y);
      zoom(before.d / now.d);
    } else if (last.button === 2) pan(dx, dy);
    else if (last.button === 1) zoom(1.005 ** dy);
    else rotate(dx, dy);
  });
  for (const over of ["pointerup", "pointercancel", "lostpointercapture"]) {
    canvas.addEventListener(over, e => held.delete(e.pointerId));
  }
  canvas.addEventListener("contextmenu", e => e.preventDefault());
  canvas.addEventListener(
    "wheel",
    e => {
      e.preventDefault();
      // In pixels, lines or pages; two fingers spread on a touchpad come as
      // a wheel with the Ctrl key, in small steps.
      const pixels = e.deltaY * [1, 16, canvas.clientHeight][e.deltaMode];
      zoom(1.0005 ** (e.ctrlKey ? 10 * pixels : pixels));
    },
    { passive: false },
  );

  const slider = element("exag");
  slider.addEventListener("input", () => {
    stretch = Number(slider.value);
    element("exagv").textContent = `×${stretch}`;
    redraw();
  });
  addEventListener("resize", redraw);

  // The graphics card may be taken away (sleep, a driver's restart).
  canvas.addEventListener("webglcontextlost", e => e.preventDefault());
  canvas.addEventListener("webglcontextrestored", () => {
    build();
    redraw();
  });

  build();
  redraw();
})();
