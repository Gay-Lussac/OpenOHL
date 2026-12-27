// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// The terrain background of a network's viewer (roadmap O50): aerial photos
// under the plan, and draped over the heights in the 3D view. A background
// only: nothing is measured on it, no check reads it.
//
// The tiles come from the server by place (`fetch`, protocol 5): the ones
// the view needs, the coarse ones first, a new list replacing the one
// before. Until a tile is there — or where there is none — the next coarser
// one is drawn in its place, so moving never waits for anything.
"use strict";

const OhlBackground = (() => {
  // Pieces in one list (the server's limit is 256).
  const MAX_ASKED = 200;
  // A list at most this often, ms.
  const ASK_EVERY = 150;
  // Kept in memory: photo tiles (256 kB each), height tiles (with their
  // pictures, 1.4 MB or 4.5 MB each).
  const MAX_PHOTOS = 600;
  const MAX_HEIGHTS = 140;
  // The work on tiles in one frame, ms: the rest waits for the next.
  const BUDGET = 6;
  // Samples along a height tile, its cells, the cells drawn along a quarter.
  const SIDE = 257, CELLS = 256, Q = 64;
  // A drawn cell is this wide on the screen at most, px.
  const CELL_PX = 6;

  function med(a, b, c) {
    if (c >= Math.max(a, b)) return Math.min(a, b);
    if (c <= Math.min(a, b)) return Math.max(a, b);
    return a + b - c;
  }

  // ---- what the server sends ----------------------------------------

  // One answer: the header's length, the header, the bytes.
  function frame(buffer) {
    const n = new DataView(buffer).getUint32(0, true);
    const header = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, 4, n)));
    return { header, bytes: new Uint8Array(buffer, 4 + n) };
  }

  async function inflate(bytes) {
    const s = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate"));
    return new Uint8Array(await new Response(s).arrayBuffer());
  }

  // A height tile (kind "height.web"): the format (1), whether there are
  // gaps, the length of the residuals' four byte planes, these, the mask of
  // the gaps; heights in centimetres, each predicted from its neighbours.
  async function heights(bytes) {
    if (bytes[0] !== 1) throw new Error("a height tile of an unknown format");
    const len = new DataView(bytes.buffer, bytes.byteOffset).getUint32(2, true);
    const p = await inflate(bytes.subarray(6, 6 + len));
    const n = SIDE * SIDE;
    if (p.length !== 4 * n) throw new Error("a height tile cut short");
    const mask = bytes[1] ? await inflate(bytes.subarray(6 + len)) : null;
    return () => {
      const q = new Int32Array(n);
      const h = new Float32Array(n);
      for (let j = 0, k = 0; j < SIDE; j++) {
        for (let i = 0; i < SIDE; i++, k++) {
          const z = (p[k] | (p[n + k] << 8) | (p[2 * n + k] << 16) | (p[3 * n + k] << 24)) >>> 0;
          const r = (z >>> 1) ^ -(z & 1);
          let from = 0;
          if (j === 0) from = i === 0 ? 0 : q[k - 1];
          else if (i === 0) from = q[k - SIDE];
          else from = med(q[k - 1], q[k - SIDE], q[k - SIDE - 1]);
          q[k] = from + r;
          h[k] = mask && mask[k >> 3] & (1 << (k & 7)) ? NaN : q[k] / 100;
        }
      }
      return h;
    };
  }

  // A photo tile: the format (1), whether there are gaps, their mask, a JPEG.
  async function photo(bytes, side) {
    if (bytes[0] !== 1) throw new Error("a photo tile of an unknown format");
    const mask = bytes[1] ? bytes.subarray(2, 2 + (side * side) / 8) : null;
    const jpeg = bytes.subarray(2 + (mask ? mask.length : 0));
    const image = await createImageBitmap(new Blob([jpeg], { type: "image/jpeg" }));
    if (!mask) return image;
    const c = new OffscreenCanvas(side, side);
    const ctx = c.getContext("2d");
    ctx.drawImage(image, 0, 0);
    image.close();
    const d = ctx.getImageData(0, 0, side, side);
    for (let k = 0; k < side * side; k++) if (mask[k >> 3] & (1 << (k & 7))) d.data[4 * k + 3] = 0;
    ctx.putImageData(d, 0, 0);
    return c.transferToImageBitmap();
  }

  // ---- the mesh of a height tile ------------------------------------

  // The triangles of a quarter: Q × Q cells, then a skirt down its four
  // edges, so that no gap opens to a neighbour of another level.
  const ROW = Q + 1;
  const POINTS = ROW * ROW + 4 * ROW;
  // The skirts' upper points: west to east along the north and the south
  // edge, north to south along the west and the east one.
  const EDGES = [(i) => i, (i) => Q * ROW + i, (i) => i * ROW, (i) => i * ROW + Q];
  function triangles(gap) {
    const out = [];
    const add = (a, b, c) => {
      if (!gap || !(gap(a) || gap(b) || gap(c))) out.push(a, b, c);
    };
    for (let j = 0; j < Q; j++) {
      for (let i = 0; i < Q; i++) {
        const a = j * ROW + i, b = a + 1, c = a + ROW, d = c + 1;
        // Split from north-east to south-west, as every view does.
        add(a, c, b);
        add(b, c, d);
      }
    }
    EDGES.forEach((edge, e) => {
      const low = ROW * ROW + e * ROW;
      for (let i = 0; i < Q; i++) {
        add(edge(i), low + i, edge(i + 1));
        add(edge(i + 1), low + i, low + i + 1);
      }
    });
    return out;
  }

  // The four quarters' points (x, y, z, light), x and y from the tile's
  // north-west corner, and their triangles where there are gaps.
  function mesh(h, spacing, base) {
    const step = CELLS / 2 / Q;
    const at = (i, j) => h[Math.min(CELLS, Math.max(0, j)) * SIDE + Math.min(CELLS, Math.max(0, i))];
    const skirt = 8 * spacing;
    let lo = Infinity, hi = -Infinity;
    const quarters = [[0, 0], [1, 0], [0, 1], [1, 1]].map(([qx, qy]) => {
      const v = new Float32Array(4 * POINTS);
      let gaps = false;
      for (let j = 0, k = 0; j <= Q; j++) {
        for (let i = 0; i <= Q; i++, k++) {
          const a = (qx * Q + i) * step, b = (qy * Q + j) * step;
          const z = at(a, b);
          v[4 * k] = a * spacing;
          v[4 * k + 1] = -b * spacing;
          if (Number.isNaN(z)) {
            gaps = true;
            v[4 * k + 2] = NaN;
            continue;
          }
          v[4 * k + 2] = z - base;
          lo = Math.min(lo, z - base);
          hi = Math.max(hi, z - base);
          // Lit from the north-west, as maps are.
          const dx = (at(a + 1, b) - at(a - 1, b)) / (2 * spacing) || 0;
          const dy = (at(a, b - 1) - at(a, b + 1)) / (2 * spacing) || 0;
          v[4 * k + 3] = Math.max(0.15, (0.75 + 0.5 * dx - 0.5 * dy) / Math.hypot(1, dx, dy));
        }
      }
      EDGES.forEach((edge, e) => {
        for (let i = 0; i <= Q; i++) {
          const from = 4 * edge(i), to = 4 * (ROW * ROW + e * ROW + i);
          v.set(v.subarray(from, from + 4), to);
          v[to + 2] -= skirt;
        }
      });
      const index = gaps ? new Uint16Array(triangles((k) => Number.isNaN(v[4 * k + 2]))) : null;
      if (gaps) for (let k = 0; k < POINTS; k++) if (Number.isNaN(v[4 * k + 2])) v[4 * k + 2] = 0;
      return { v, index };
    });
    return { quarters, lo, hi };
  }

  // ---- the background -----------------------------------------------

  // `send(message)` to the server, `redraw()` when something came.
  function create({ send, redraw }) {
    let kinds = {}; // photo, height: what the server told of them
    let tiles = new Map(); // key → {at: "here" | "none", used, …}
    let ids = new Map(); // id → key, of everything asked for
    let asked = new Map(); // key → id: not answered yet
    let next = 1;
    let clock = 0;
    let timer = 0, last = 0;
    let wishes = new Map(); // key → {kind, level, x, y, near}
    let work = []; // tiles that came, to be made ready for drawing
    let generation = 0;
    const stats = { asked: 0, came: 0, bytes: 0, failed: 0 };

    const keyOf = (kind, level, x, y) => `${kind} ${level}/${x}/${y}`;
    const size = (k, level) => k.cell * Math.pow(2, level) * k.side;

    function clear() {
      generation++;
      for (const t of tiles.values()) free(t);
      tiles = new Map();
      ids = new Map();
      asked = new Map();
      wishes = new Map();
      work = [];
    }

    function free(t) {
      if (t.image) t.image.close();
      if (t.mesh) t.mesh.destroy();
    }

    // What the server has (none: no background).
    function set(list) {
      clear();
      kinds = {};
      for (const k of list || []) {
        if (k.kind === "photo") kinds.photo = k;
        if (k.kind === "height.web" && window.DecompressionStream) kinds.height = k;
      }
    }

    function wish(kind, level, x, y, near) {
      const key = keyOf(kind, level, x, y);
      const t = tiles.get(key);
      if (t) {
        t.used = clock;
        return t;
      }
      const w = wishes.get(key);
      if (!w) wishes.set(key, { kind, level, x, y, near });
      else w.near = Math.min(w.near, near);
      return null;
    }

    // The tile, or the next coarser one there is; what is missing on the
    // way is wished for.
    function best(kind, level, x, y, near) {
      const k = kinds[kind];
      let found = null;
      const chain = [];
      for (let l = level, a = x, b = y; l <= k.coarsest; l++, a >>= 1, b >>= 1) chain.push([l, a, b]);
      // From the coarsest: where that has nothing, no finer one has.
      for (const [l, a, b] of chain.reverse()) {
        const t = wish(kind, l, a, b, near);
        if (t && t.at === "here") found = t;
        if (t && t.at === "none" && l >= k.everywhere) break;
      }
      return found;
    }

    // ---- asking -----------------------------------------------------

    function ask() {
      timer = 0;
      last = performance.now();
      const list = [...wishes.entries()];
      list.sort((a, b) => b[1].level - a[1].level || a[1].near - b[1].near);
      const now = new Map();
      const items = [];
      for (const [key, w] of list.slice(0, MAX_ASKED)) {
        let id = asked.get(key);
        if (id === undefined) {
          id = next++;
          ids.set(id, key);
        }
        now.set(key, id);
        items.push({ id, kind: w.kind === "height" ? "height.web" : w.kind, of: kinds[w.kind].of, level: w.level, x: w.x, y: w.y });
      }
      const same = now.size === asked.size && [...now.keys()].every((k) => asked.has(k));
      asked = now;
      // What is not in the list any more may still be on its way.
      while (ids.size > 4000) ids.delete(ids.keys().next().value);
      if (!same) {
        stats.asked += items.length;
        send({ type: "fetch", queue: "view", items });
      }
    }

    function askSoon() {
      if (timer) return;
      const wait = Math.max(0, last + ASK_EVERY - performance.now());
      timer = setTimeout(ask, wait);
    }

    // The server did not take the list: the same again in a while.
    function refused() {
      asked = new Map();
      last = performance.now() + 1000;
      redraw();
    }

    // ---- what comes -------------------------------------------------

    function receive(buffer) {
      const { header, bytes } = frame(buffer);
      const key = ids.get(header.id);
      if (key === undefined) return;
      ids.delete(header.id);
      asked.delete(key);
      wishes.delete(key);
      if (header.state !== "sent") {
        tiles.set(key, { at: "none", used: clock });
        redraw();
        return;
      }
      stats.came++;
      stats.bytes += bytes.length;
      const mine = generation;
      const kind = key.split(" ")[0];
      const made = kind === "photo" ? photo(bytes, kinds.photo.side) : heights(bytes);
      made.then((m) => {
        if (mine !== generation) {
          if (m.close) m.close();
          return;
        }
        if (kind === "photo") tiles.set(key, { at: "here", used: clock, key, image: m });
        else work.push([key, m]);
        redraw();
      }, () => {
        stats.failed++;
        if (mine === generation) tiles.set(key, { at: "none", used: clock });
      });
    }

    function forget() {
      for (const [kind, most] of [["photo", MAX_PHOTOS], ["height", MAX_HEIGHTS]]) {
        const all = [...tiles.entries()].filter(([k, t]) => t.at === "here" && k.startsWith(kind));
        if (all.length <= most) continue;
        all.sort((a, b) => a[1].used - b[1].used);
        for (const [k, t] of all.slice(0, all.length - most)) {
          if (t.used >= clock - 1) break;
          free(t);
          tiles.delete(k);
        }
      }
      // The answers "none" cost little, but not nothing.
      if (tiles.size > 20000) for (const [k, t] of tiles) if (t.at === "none" && t.used < clock - 1) tiles.delete(k);
    }

    // The photos over rectangle x0 … x1, y1 … y0 (north), at `metres` a
    // pixel, seen from `away` m: the tiles to draw, the coarse ones first.
    function cover(x0, y1, x1, y0, metres, away) {
      const k = kinds.photo;
      let level = k.finest;
      while (level < k.coarsest && k.cell * Math.pow(2, level + 1) <= metres * 1.001) level++;
      const s = size(k, level);
      const a0 = Math.floor((x0 - k.x0) / s), a1 = Math.ceil((x1 - k.x0) / s);
      const b0 = Math.floor((k.y0 - y0) / s), b1 = Math.ceil((k.y0 - y1) / s);
      const cx = (a0 + a1) / 2, cy = (b0 + b1) / 2;
      const out = new Set();
      if ((a1 - a0) * (b1 - b0) > 4000) return [];
      for (let b = b0; b < b1; b++) {
        for (let a = a0; a < a1; a++) {
          const t = best("photo", level, a, b, away + Math.hypot(a + 0.5 - cx, b + 0.5 - cy) * s);
          if (t) out.add(t);
        }
      }
      return [...out].map((t) => {
        const [l, x, y] = t.key.split(" ")[1].split("/").map(Number);
        return { t, l, x, y, s: size(k, l) };
      }).sort((p, q) => q.l - p.l);
    }

    function start() {
      clock++;
      wishes = new Map();
    }

    function end() {
      forget();
      askSoon();
    }

    // Draws the photos under the plan. `area`: x0, y0, x1, y1 on the
    // ground; `metres`: a pixel of the screen; `to(x, y)`: its place there.
    function plan(ctx, area, metres, to) {
      if (!kinds.photo) return 0;
      start();
      const k = kinds.photo;
      const list = cover(area[0], area[1], area[2], area[3], metres, 0);
      for (const { t, x, y, s } of list) {
        const p = to(k.x0 + x * s, k.y0 - y * s), q = to(k.x0 + (x + 1) * s, k.y0 - (y + 1) * s);
        // On whole pixels: no seam between two tiles.
        const px = Math.round(p[0]), py = Math.round(p[1]);
        ctx.drawImage(t.image, px, py, Math.round(q[0]) - px, Math.round(q[1]) - py);
      }
      end();
      return list.length;
    }

    // ---- 3D ---------------------------------------------------------

    // The height tiles that came made into meshes, a few each frame.
    function ready(gpu, origin, until) {
      while (work.length && performance.now() < until) {
        const [key, make] = work.shift();
        const [level, x, y] = key.split(" ")[1].split("/").map(Number);
        const k = kinds.height, s = size(k, level);
        const m = mesh(make(), k.cell * Math.pow(2, level), origin[2]);
        const corner = [k.x0 + x * s - origin[0], k.y0 - y * s - origin[1]];
        tiles.set(key, {
          at: "here", used: clock, key, level, x, y, lo: m.lo, hi: m.hi, corner, size: s, made: "",
          mesh: gpu.mesh(m.quarters, corner, s),
        });
      }
    }

    // The picture of a height tile, composed of the photos over it.
    function dress(t, origin, away) {
      const k = kinds.photo;
      const x0 = t.corner[0] + origin[0], y0 = t.corner[1] + origin[1];
      const fine = t.level === kinds.height.finest && size(k, k.finest) / k.side < t.size / 512;
      const px = fine ? 1024 : 512;
      const list = cover(x0, y0 - t.size, x0 + t.size, y0, t.size / px, away);
      const made = list.map((p) => p.t.key).join();
      if (made === t.made) return;
      const c = new OffscreenCanvas(px, px);
      const ctx = c.getContext("2d");
      const m = px / t.size;
      for (const { t: p, x, y, s } of list) {
        const l = Math.round((k.x0 + x * s - x0) * m), o = Math.round((y0 - (k.y0 - y * s)) * m);
        const r = Math.round((k.x0 + (x + 1) * s - x0) * m), b = Math.round((y0 - (k.y0 - (y + 1) * s)) * m);
        ctx.drawImage(p.image, l, o, r - l, b - o);
      }
      t.mesh.dress(c);
      t.made = made;
    }

    // The quarters of the terrain to draw with `matrix` seen from `eye`
    // (both from `origin`), `height` px high and `f` the lens.
    function terrain(gpu, matrix, eye, height, f, origin) {
      if (!kinds.height) return [];
      start();
      const until = performance.now() + BUDGET;
      ready(gpu, origin, until);
      const k = kinds.height;
      const out = [];
      const drawn = new Map(); // tile → how near it comes
      const seen = (x0, y0, s, lo, hi) => {
        const beyond = [0, 0, 0, 0, 0];
        for (let c = 0; c < 8; c++) {
          const p = [x0 + (c & 1 ? s : 0), y0 - (c & 2 ? s : 0), c & 4 ? hi : lo];
          const q = [0, 1, 2, 3].map((r) => matrix[r] * p[0] + matrix[4 + r] * p[1] + matrix[8 + r] * p[2] + matrix[12 + r]);
          if (q[0] < -q[3]) beyond[0]++;
          if (q[0] > q[3]) beyond[1]++;
          if (q[1] < -q[3]) beyond[2]++;
          if (q[1] > q[3]) beyond[3]++;
          if (q[2] > q[3]) beyond[4]++;
        }
        return !beyond.includes(8);
      };
      const far = (x0, y0, s, lo, hi) => {
        const dx = Math.max(x0 - eye[0], 0, eye[0] - x0 - s);
        const dy = Math.max(y0 - s - eye[1], 0, eye[1] - y0);
        const dz = Math.max(lo - eye[2], 0, eye[2] - hi);
        return Math.hypot(dx, dy, dz);
      };
      // A tile not there yet is passed through: the finer ones under it are
      // wished for at once, its quarter of the coarser one drawn meanwhile.
      const visit = (level, x, y, lo, hi, draw) => {
        const s = size(k, level);
        const x0 = k.x0 + x * s - origin[0], y0 = k.y0 - y * s - origin[1];
        const t = wish("height", level, x, y, far(x0, y0, s, lo, hi));
        if (t && t.at === "none") return false;
        const here = !!t && draw;
        if (t) [lo, hi] = [t.lo, t.hi];
        const cell = k.cell * Math.pow(2, level) * (CELLS / 2 / Q);
        for (let c = 0; c < 4; c++) {
          const h = s / 2, a = x0 + (c & 1) * h, b = y0 - (c >> 1) * h;
          if (!seen(a, b, h, lo - 8 * cell, hi)) continue;
          const d = Math.max(far(a, b, h, lo, hi), 1);
          const split = level > k.finest && (cell * f * height) / (2 * d) > CELL_PX;
          if (split && visit(level - 1, 2 * x + (c & 1), 2 * y + (c >> 1), lo, hi, here)) continue;
          if (!here) continue;
          out.push(t.mesh.quarter(c));
          drawn.set(t, Math.min(d, drawn.has(t) ? drawn.get(t) : Infinity));
        }
        return here;
      };
      // The coarsest level is one tile of the whole.
      const s = size(k, k.coarsest);
      visit(k.coarsest, 0, 0, eye[2] - s, eye[2], true);
      if (kinds.photo) {
        // The near ones first; what the frame has no time for comes next.
        const list = [...drawn].sort((a, b) => a[1] - b[1]);
        let late = false;
        for (const [t, away] of list) {
          if (performance.now() < until) dress(t, origin, away);
          else late = true;
        }
        if (late) redraw();
      }
      if (work.length) redraw();
      end();
      return out;
    }

    return {
      set, receive, refused, plan, terrain, stats, clear,
      get photos() { return !!kinds.photo; },
      get heights() { return !!kinds.height; },
      get waiting() { return asked.size; },
      // What must be said wherever it is drawn.
      credit(heightsToo) {
        const of = (k, what) => (k && k.credit ? `${what}: ${k.credit}` : "");
        return ["background only, no check reads it", of(kinds.photo, "photos"), heightsToo ? of(kinds.height, "heights") : ""]
          .filter(Boolean).join(" · ");
      },
    };
  }

  return { create, triangles: () => new Uint16Array(triangles(null)), heights, mesh, frame };
})();
