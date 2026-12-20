// Two pieces of cloth, joined by one thread per rehearsed call. Verlet physics, no library for it.
import {
  AmbientLight, BoxGeometry, BufferAttribute, BufferGeometry, CanvasTexture, Color, CylinderGeometry, DirectionalLight, DoubleSide, DynamicDrawUsage,
  HemisphereLight, InstancedMesh, Matrix4, Mesh, MeshPhysicalMaterial, MeshStandardMaterial, PCFSoftShadowMap, PerspectiveCamera, Plane, PlaneGeometry,
  Quaternion, Raycaster, RepeatWrapping, Scene, ShadowMaterial, SphereGeometry, SRGBColorSpace, Vector2, Vector3, WebGLRenderer,
} from "three";

const W = 6, COLS = 61, STEP = W / (COLS - 1), TOP = 19, BOTTOM = 21, GAP = 0.62;
const TOP_Y = 2.15, MID = TOP_Y - (TOP - 1) * STEP, LOW_Y = MID - GAP;
export const TONES = { same: "#4a1414", fixed: "#4a1414", changed: "#e09a7c", lost: "#c94e4e", opened: "#c94e4e", broken: "#c94e4e", inconclusive: "#8f9f86" };

class Panel {
  constructor(rows, y) {
    this.rows = rows; this.y = y;
    const n = rows * COLS;
    this.p = new Float32Array(n * 3); this.q = new Float32Array(n * 3); this.home = new Float32Array(n * 3);
    this.free = new Uint8Array(n).fill(1);
    const uv = new Float32Array(n * 2), index = [], links = [];
    const link = (a, b, k) => links.push(a, b, k);
    for (let r = 0; r < rows; r++) for (let c = 0; c < COLS; c++) {
      const i = r * COLS + c;
      this.home.set([-W / 2 + c * STEP, y - r * STEP, (0.085 * Math.sin(c * 0.52 + r * 0.05 + y) + 0.04 * Math.sin(c * 0.21 - r * 0.09)) * Math.min(1, 0.45 + r * 0.05)], i * 3);
      uv.set([c / (COLS - 1), 1 - r / (rows - 1)], i * 2);
      if (c + 1 < COLS) link(i, i + 1, 1);
      if (r + 1 < rows) link(i, i + COLS, 1);
      if (c + 1 < COLS && r + 1 < rows) { link(i, i + COLS + 1, 0.5); link(i + 1, i + COLS, 0.5); index.push(i, i + COLS, i + 1, i + 1, i + COLS, i + COLS + 1); }
      if (c + 3 < COLS) link(i, i + 3, 0.12);
      if (r + 3 < rows) link(i, i + 3 * COLS, 0.12);
    }
    this.p.set(this.home); this.q.set(this.home);
    this.n = links.length / 3; this.a = new Uint16Array(this.n); this.b = new Uint16Array(this.n); this.k = new Float32Array(this.n); this.len = new Float32Array(this.n);
    for (let i = 0; i < this.n; i++) {
      const a = (this.a[i] = links[i * 3]), b = (this.b[i] = links[i * 3 + 1]);
      this.k[i] = links[i * 3 + 2];
      const ca = a % COLS, cb = b % COLS;
      this.len[i] = Math.hypot((ca - cb) * STEP, (((a - ca) - (b - cb)) / COLS) * STEP) * (ca === cb ? 1.005 : 1.035);
    }
    const g = (this.geometry = new BufferGeometry());
    this.attr = new BufferAttribute(this.p, 3).setUsage(DynamicDrawUsage);
    g.setAttribute("position", this.attr); g.setAttribute("uv", new BufferAttribute(uv, 2)); g.setIndex(index);
  }
  move(gravity, wind, t) {
    const { p, q, free } = this;
    for (let i = 0, j = 0; i < free.length; i++, j += 3) {
      if (!free[i]) continue;
      const x = p[j], y = p[j + 1], z = p[j + 2];
      const w = wind * (Math.sin(x * 1.1 + t * 0.9) + 0.6 * Math.sin(y * 1.7 - t * 1.3));
      p[j] += (x - q[j]) * 0.984; p[j + 1] += (y - q[j + 1]) * 0.99 - gravity; p[j + 2] += (z - q[j + 2]) * 0.975 + w;
      q[j] = x; q[j + 1] = y; q[j + 2] = z;
    }
  }
  relax() {
    const { p, a, b, k, len, free } = this;
    for (let i = 0; i < this.n; i++) {
      const u = a[i] * 3, v = b[i] * 3, fu = free[a[i]], fv = free[b[i]];
      if (!fu && !fv) continue;
      const x = p[v] - p[u], y = p[v + 1] - p[u + 1], z = p[v + 2] - p[u + 2], d = Math.sqrt(x * x + y * y + z * z) || 1e-6;
      const s = ((d - len[i]) / d) * k[i] / (fu + fv);
      if (fu) { p[u] += x * s; p[u + 1] += y * s; p[u + 2] += z * s; }
      if (fv) { p[v] -= x * s; p[v + 1] -= y * s; p[v + 2] -= z * s; }
    }
  }
}

const canvas = (w, h) => Object.assign(document.createElement("canvas"), { width: w, height: h });
function weave(twill) {
  const c = canvas(32, 32), g = c.getContext("2d");
  for (let y = 0; y < 32; y += 4) for (let x = 0; x < 32; x += 4) {
    const over = twill ? ((x + y) / 4) % 4 < 2 : ((x + y) / 4) % 2 === 0;
    const v = over ? 205 : 70;
    g.fillStyle = `rgb(${v},${v},${v})`; g.fillRect(x, y, 4, 4);
    g.fillStyle = "rgba(0,0,0,.35)"; over ? g.fillRect(x, y + 3, 4, 1) : g.fillRect(x + 3, y, 1, 4);
  }
  const t = new CanvasTexture(c); t.wrapS = t.wrapT = RepeatWrapping; t.repeat.set(W * 9, W * 3); t.anisotropy = 8;
  return t;
}
function fibres(g, w, h, dark, light, n) {
  for (let i = 0; i < n; i++) {
    g.fillStyle = i % 2 ? dark : light;
    const along = i % 4 < 2; g.fillRect(Math.random() * w, Math.random() * h, along ? 10 + Math.random() * 60 : 1, along ? 1 : 10 + Math.random() * 60);
  }
}
const TW = 2048, TH = [614, 682];
function paintOld(c, label, sub) {
  const g = c.getContext("2d"), h = c.height;
  g.fillStyle = "#4a1414"; g.fillRect(0, 0, TW, h);
  fibres(g, TW, h, "rgba(20,2,2,.2)", "rgba(230,150,130,.08)", 9000);
  for (let x = 34; x < TW; x += 68) { // chalk stripe
    g.fillStyle = "rgba(248,252,172,.5)";
    for (let y = 0; y < h; y += 7) g.fillRect(x + Math.random() * 1.4, y, 2.2, 4.5);
  }
  g.fillStyle = "rgba(10,0,0,.35)"; g.fillRect(0, h - 40, TW, 3);
  g.save(); g.translate(150, 170); g.rotate(-0.012);
  g.shadowColor = "rgba(0,0,0,.5)"; g.shadowBlur = 14; g.shadowOffsetY = 5; g.fillStyle = "#fdfee4"; g.fillRect(0, 0, 640, 236); g.shadowColor = "transparent";
  g.strokeStyle = "#c94e4e"; g.lineWidth = 4; g.setLineDash([15, 9]); g.strokeRect(13, 13, 614, 210); g.setLineDash([]);
  g.fillStyle = "#4a1414"; g.font = '600 68px "Funnel Display Variable", sans-serif'; g.fillText(label, 44, 112, 552);
  g.font = '500 40px "Spline Sans Mono Variable", monospace'; g.fillStyle = "#6b3a35"; g.fillText(sub, 44, 180, 552);
  g.restore();
}
function paintNew(c, label, sub) {
  const g = c.getContext("2d"), h = c.height;
  g.fillStyle = "#f8fcac"; g.fillRect(0, 0, TW, h);
  fibres(g, TW, h, "rgba(74,20,20,.06)", "rgba(255,255,255,.6)", 12000);
  g.strokeStyle = "#4a1414"; g.fillStyle = "#4a1414"; g.lineWidth = 3.5;
  g.setLineDash([26, 14]); g.strokeRect(34, 40, TW - 68, h - 84); g.setLineDash([]);
  for (let x = 190; x < TW; x += 278) { g.beginPath(); g.moveTo(x - 15, h - 44); g.lineTo(x, h - 74); g.lineTo(x + 15, h - 44); g.fill(); } // notches
  g.beginPath(); g.moveTo(1130, 520); g.lineTo(1850, 250); g.moveTo(1130, 520); g.lineTo(1172, 486); g.moveTo(1130, 520); g.lineTo(1184, 523); g.moveTo(1850, 250); g.lineTo(1797, 248); g.moveTo(1850, 250); g.lineTo(1811, 286); g.stroke();
  g.beginPath(); g.moveTo(1010, h); g.bezierCurveTo(1060, 420, 1420, 520, 1520, 40); g.setLineDash([8, 12]); g.stroke(); g.setLineDash([]);
  g.font = '600 98px "Funnel Display Variable", sans-serif'; g.fillText(label, 112, 300, 860);
  g.font = '500 46px "Spline Sans Mono Variable", monospace'; g.fillText(sub, 116, 372, 860);
}

export class Fitting {
  constructor(el, stage, { calm, pick } = {}) {
    this.el = el; this.stage = stage; this.calm = calm; this.pick = pick; this.t = 0; this.threads = []; this.held = true; this.on = -1; this.visible = true; this.quiet = 0; this.less = 0;
    const r = (this.r = new WebGLRenderer({ canvas: el, alpha: true, antialias: true, powerPreference: "high-performance" }));
    r.shadowMap.enabled = true; r.shadowMap.type = PCFSoftShadowMap; r.outputColorSpace = SRGBColorSpace;
    const s = (this.scene = new Scene());
    this.camera = new PerspectiveCamera(26, 1, 0.1, 80);
    s.add(new HemisphereLight("#fffff2", "#9dbd9f", 1.5), new AmbientLight("#fff", 0.35));
    const sun = this.sun = new DirectionalLight("#fffbe8", 3.1); sun.position.set(-4.5, 6.5, 7.5); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); sun.shadow.radius = 7; sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.02;
    Object.assign(sun.shadow.camera, { left: -6, right: 7, top: 5, bottom: -8, near: 1, far: 24 }); s.add(sun);
    const rim = new DirectionalLight("#e9ffe4", 1.1); rim.position.set(6, 1, 3); s.add(rim);
    const wall = new Mesh(new PlaneGeometry(60, 40), new ShadowMaterial({ color: "#2c4a2f", opacity: 0.3 })); wall.position.z = -0.95; wall.receiveShadow = true; s.add(wall);

    this.top = new Panel(TOP, TOP_Y); this.low = new Panel(BOTTOM, LOW_Y);
    this.ct = canvas(TW, TH[0]); this.cl = canvas(TW, TH[1]);
    const tex = c => { const t = new CanvasTexture(c); t.colorSpace = SRGBColorSpace; t.anisotropy = 8; return t; };
    this.tt = tex(this.ct); this.tl = tex(this.cl);
    const cloth = (map, twill, sheen) => new MeshPhysicalMaterial({ map, bumpMap: weave(twill), bumpScale: 1.3, side: DoubleSide, roughness: 0.94, sheen: 0.6, sheenRoughness: 0.55, sheenColor: new Color(sheen) });
    this.mt = new Mesh(this.top.geometry, cloth(this.tt, true, "#c94e4e")); this.ml = new Mesh(this.low.geometry, cloth(this.tl, false, "#fffff0"));
    for (const m of [this.mt, this.ml]) { m.castShadow = m.receiveShadow = true; m.frustumCulled = false; s.add(m); }

    const steel = new MeshStandardMaterial({ color: "#4a1414", metalness: 0.2, roughness: 0.32 });
    const rail = new Mesh(new CylinderGeometry(0.035, 0.035, 30, 16), steel); rail.rotation.z = Math.PI / 2; rail.position.set(15 - W / 2 - 0.22, TOP_Y + 0.17, 0); rail.castShadow = true; s.add(rail);
    const knob = new Mesh(new SphereGeometry(0.085, 20, 16), steel); knob.position.set(-W / 2 - 0.24, TOP_Y + 0.17, 0); knob.castShadow = true; s.add(knob);
    for (let c = 0; c < COLS; c += 6) {
      this.top.free[c] = 0;
      const peg = new Mesh(new BoxGeometry(0.085, 0.36, 0.13), new MeshStandardMaterial({ color: "#c94e4e", roughness: 0.7 })); peg.position.set(-W / 2 + c * STEP, TOP_Y + 0.07, this.top.home[c * 3 + 2]); peg.castShadow = true; s.add(peg);
    }
    const yarn = new MeshStandardMaterial({ roughness: 0.75 });
    this.cords = new InstancedMesh(new CylinderGeometry(1, 1, 1, 7), yarn, 1600); this.knots = new InstancedMesh(new SphereGeometry(1, 10, 8), yarn, 600);
    for (const m of [this.cords, this.knots]) { m.castShadow = true; m.frustumCulled = false; m.count = 0; s.add(m); }
    this.ray = new Raycaster(); this.mouse = { x: 0, y: 0 }; this.hold(true); this.label("", "", "", "");
    this.listen(); this.layout(); this.last = performance.now();
    if (calm) for (let i = 0; i < 160; i++) this.step();
    requestAnimationFrame(t => this.frame(t));
  }
  label(a, b, c, d) { this.words = [a, b, c, d]; paintOld(this.ct, a, b); paintNew(this.cl, c, d); this.tt.needsUpdate = this.tl.needsUpdate = true; }
  hold(yes) { this.held = yes; for (let c = 0; c < COLS; c++) this.low.free[c] = yes ? 0 : 1; this.quiet = 0; }

  /** Takes the old threads out and puts the new piece back in place, ready for `room` calls. */
  ready(room) { this.threads = []; this.room = room; this.hold(true); this.on = -1; }
  sew(status) {
    const i = this.threads.length, room = Math.max(this.room || 0, i + 1);
    this.threads.push({ status, born: this.t, snapped: false, i });
    this.threads.forEach((t, n) => (t.col = Math.round(1 + ((n + 0.5) / room) * (COLS - 3)), (t.off = ((n + 0.5) / room) * (COLS - 3) + 1 - t.col)));
    this.quiet = 0;
  }
  /** Lets go of the new piece. Threads of calls that failed or lost their data give way one after another. */
  release() {
    let n = 0;
    for (const t of this.threads) if (["broken", "lost", "opened"].includes(t.status)) t.snapAt = this.t + 0.25 + n++ * Math.min(0.14, 1.4 / this.threads.length);
    if (this.threads.length) this.hold(false);
  }
  end(panel, i, out) { const p = panel.p, j = i * 3; return out.set(p[j], p[j + 1], p[j + 2]); }
  snap(t) {
    t.snapped = true;
    const a = this.end(this.top, (TOP - 1) * COLS + t.col, new Vector3()), b = this.end(this.low, t.col, new Vector3());
    t.rope = Array.from({ length: 7 }, (_, k) => { const v = a.clone().lerp(b, (k / 6) * 0.72); v.z += 0.03; return { v, o: v.clone().add(new Vector3((Math.random() - 0.5) * 0.05, -0.05, (Math.random() - 0.6) * 0.05)) }; });
    t.curl = Math.random() - 0.5;
  }
  step() {
    const dt = 1 / 120, g = 9.8 * dt * dt * 0.8, { top, low } = this;
    this.t += dt;
    const breeze = this.calm ? 0 : 0.000011 * (1 + 0.6 * Math.sin(this.t * 0.5));
    top.move(g, breeze, this.t); low.move(g, breeze, this.t);
    if (this.held) for (let j = 0; j < COLS * 3; j++) low.p[j] += (low.home[j] - low.p[j]) * 0.045, low.q[j] = low.p[j];
    if (this.held && low.p[(low.free.length - 1) * 3 + 1] > LOW_Y + 0.2) for (let j = 1; j < low.p.length; j += 3) low.p[j] -= 0.004;
    for (const t of this.threads) if (t.snapAt && !t.snapped && this.t > t.snapAt) this.snap(t);
    const grab = this.grab;
    for (let k = 0; k < 7; k++) {
      top.relax(); low.relax();
      if (!this.held) for (const t of this.threads) {
        if (t.snapped) continue;
        const u = ((TOP - 1) * COLS + t.col) * 3, v = t.col * 3, p = top.p, q = low.p;
        const x = q[v] - p[u], y = q[v + 1] - p[u + 1], z = q[v + 2] - p[u + 2], d = Math.hypot(x, y, z) || 1e-6;
        if (d < GAP) continue;
        const s = ((d - GAP) / d) * 0.5;
        p[u] += x * s; p[u + 1] += y * s; p[u + 2] += z * s; q[v] -= x * s; q[v + 1] -= y * s; q[v + 2] -= z * s;
      }
      if (grab) for (const [i, w] of grab.near) { const j = i * 3, p = grab.panel.p; if (!grab.panel.free[i]) continue; p[j] += (grab.to.x - p[j]) * w; p[j + 1] += (grab.to.y - p[j + 1]) * w; p[j + 2] += (grab.to.z - p[j + 2]) * w; }
    }
    for (const t of this.threads) if (t.rope) {
      const r = t.rope, a = this.end(top, (TOP - 1) * COLS + t.col, new Vector3()); a.z += 0.03; a.x += t.off * STEP;
      r.forEach(({ v, o }, k) => { const x = v.x, y = v.y, z = v.z; v.x += (x - o.x) * 0.965 + t.curl * k * 2e-5; v.y += (y - o.y) * 0.965 - g * 0.8; v.z += (z - o.z) * 0.965; o.set(x, y, z); });
      for (let k = 0; k < 4; k++) { r[0].v.copy(a); for (let i = 1; i < r.length; i++) { const A = r[i - 1].v, B = r[i].v, d = B.clone().sub(A), l = d.length() || 1e-6; d.multiplyScalar((l - GAP * 0.13) / l); i > 1 ? (A.addScaledVector(d, 0.5), B.addScaledVector(d, -0.5)) : B.sub(d); } }
    }
  }
  draw() {
    const m = new Matrix4(), q = new Quaternion(), up = new Vector3(0, 1, 0), d = new Vector3(), mid = new Vector3(), size = new Vector3(), col = new Color();
    let n = 0, k = 0;
    const thick = Math.max(0.012, Math.min(0.022, 0.5 / Math.max(14, this.threads.length)));
    const cord = (a, b, w) => { d.subVectors(b, a); const l = d.length(); if (l < 1e-4 || n >= 1600) return; m.compose(mid.addVectors(a, b).multiplyScalar(0.5), q.setFromUnitVectors(up, d.divideScalar(l)), size.set(w, l + w * 0.8, w)); this.cords.setMatrixAt(n, m); this.cords.setColorAt(n++, col); };
    const knot = (a, w) => { if (k >= 600) return; m.compose(a, q.identity(), size.set(w, w, w)); this.knots.setMatrixAt(k, m); this.knots.setColorAt(k++, col); };
    const at = (panel, row, c, off) => { const v = this.end(panel, row * COLS + c, new Vector3()); v.x += off * STEP; v.z += 0.035; return v; };
    for (const t of this.threads) {
      const w = thick * (t.i === this.on ? 1.9 : 1) * (t.status === "inconclusive" ? 0.7 : 1);
      col.set(TONES[t.status] || "#fff");
      const a0 = at(this.top, TOP - 3, t.col, t.off), a = at(this.top, TOP - 1, t.col, t.off), b = at(this.low, 0, t.col, t.off), b0 = at(this.low, 2, t.col, t.off);
      const tone = col.clone(); if (t.status === "same" || t.status === "fixed") col.set("#f8fcac"); knot(a0, w * 1.9); cord(a0, a, w); col.copy(tone);
      if (t.rope) { for (let i = 1; i < t.rope.length; i++) cord(t.rope[i - 1].v, t.rope[i].v, w); const e = b.clone().add(new Vector3(0.04, 0.12, 0.06)); cord(b0, b, w); cord(b, e, w); knot(b0, w * 1.9); continue; }
      const grow = this.calm ? 1 : Math.min(1, (this.t - t.born) / 0.22);
      if (grow < 1) { cord(a, a.clone().lerp(b, grow), w); continue; }
      const s = a.clone().lerp(b, 0.5); s.z += 0.03; cord(a, s, w); cord(s, b, w); cord(b, b0, w); knot(b0, w * 1.9);
    }
    this.cords.count = n; this.knots.count = k;
    for (const x of [this.cords, this.knots]) { x.instanceMatrix.needsUpdate = true; if (x.instanceColor) x.instanceColor.needsUpdate = true; }
    for (const p of [this.top, this.low]) { p.attr.needsUpdate = true; p.geometry.computeVertexNormals(); }
    const c = this.camera;
    c.position.x += (this.mouse.x * 0.75 - 0.5 - c.position.x) * 0.05; c.position.y += (0.1 - this.mouse.y * 0.35 - c.position.y) * 0.05; c.lookAt(0, -0.1, 0);
    this.r.render(this.scene, c);
  }
  // A machine without a graphics card gets fewer pixels, then no shadows, then fewer pictures, so the answers never wait for the cloth.
  ease(ms) {
    this.pace = this.pace ?? { n: -6, sum: 0 }; const p = this.pace;
    if (++p.n > 0) p.sum += Math.min(ms, 500);
    if (p.n < 10) return;
    if (p.sum / p.n > 45 && this.less < 3) {
      this.less++;
      if (this.less === 2) this.sun.castShadow = false;
      this.layout();
    }
    this.pace = { n: -2, sum: 0 };
  }
  frame(now) {
    requestAnimationFrame(t => this.frame(t));
    if (!this.visible || document.hidden) { this.last = now; this.pace = null; return; }
    if (this.less === 3 && now - this.last < 240) return;
    if (this.less < 3) this.ease(now - this.last);
    let n = Math.max(1, Math.min(this.less === 3 ? 12 : 5, Math.round((now - this.last) / (1000 / 120))));
    this.last = now;
    for (; n > 0; n--) this.step();
    this.draw();
  }
  layout() {
    const c = this.el.parentElement, w = c.clientWidth, h = c.clientHeight, s = this.stage.getBoundingClientRect(), o = c.getBoundingClientRect();
    if (!w || !h) return;
    this.r.setPixelRatio(Math.min(devicePixelRatio, 2) * [1, 0.6, 0.5, 0.5][this.less]); this.r.setSize(w, h, false);
    const unit = Math.min(s.width / (W + 0.5), s.height / 5.1), view = h / unit;
    this.camera.aspect = w / h; this.camera.position.z = view / 2 / Math.tan((13 * Math.PI) / 180);
    const cx = s.left - o.left + s.width / 2, cy = s.top - o.top + s.height / 2;
    this.camera.setViewOffset(w, h, w / 2 - cx, h / 2 - cy, w, h); this.camera.updateProjectionMatrix();
  }
  point(e) { const b = this.el.getBoundingClientRect(); return new Vector2(((e.clientX - b.left) / b.width) * 2 - 1, 1 - ((e.clientY - b.top) / b.height) * 2); }
  nearest(e) {
    const b = this.el.getBoundingClientRect(); let best = 14, hit = -1;
    for (const t of this.threads) {
      const a = this.end(this.top, (TOP - 1) * COLS + t.col, new Vector3()); a.x += t.off * STEP; a.y -= GAP / 2; a.project(this.camera);
      const x = Math.abs(((a.x + 1) / 2) * b.width + b.left - e.clientX), y = Math.abs(((1 - a.y) / 2) * b.height + b.top - e.clientY);
      if (y < 70 && x < best) { best = x; hit = t.i; }
    }
    return hit;
  }
  listen() {
    new ResizeObserver(() => this.layout()).observe(this.el.parentElement);
    new IntersectionObserver(([e]) => (this.visible = e.isIntersecting)).observe(this.el);
    const s = this.stage, plane = new Plane(), hit = new Vector3();
    addEventListener("pointermove", e => {
      if (!this.calm) { this.mouse.x = (e.clientX / innerWidth) * 2 - 1; this.mouse.y = (e.clientY / innerHeight) * 2 - 1; }
      if (this.grab) { this.ray.setFromCamera(this.point(e), this.camera); if (this.ray.ray.intersectPlane(plane, hit)) this.grab.to.copy(hit); }
    });
    s.addEventListener("pointermove", e => { if (this.grab) return; const i = this.nearest(e); s.style.cursor = i >= 0 ? "pointer" : "grab"; if (i >= 0 && i !== this.on) this.pick?.(i); });
    s.addEventListener("pointerdown", e => {
      const i = this.nearest(e); if (i >= 0) return this.pick?.(i);
      this.ray.setFromCamera(this.point(e), this.camera);
      for (const m of [this.mt, this.ml]) m.geometry.computeBoundingSphere();
      const h = this.ray.intersectObjects([this.mt, this.ml])[0]; if (!h) return;
      const panel = h.object === this.mt ? this.top : this.low, near = [];
      for (let j = 0; j < panel.free.length; j++) { const l = Math.hypot(panel.p[j * 3] - h.point.x, panel.p[j * 3 + 1] - h.point.y, panel.p[j * 3 + 2] - h.point.z); if (l < 0.26) near.push([j, 0.5 * (1 - l / 0.26)]); }
      const to = h.point.clone(); to.z += 0.5; plane.setFromNormalAndCoplanarPoint(new Vector3(0, 0, 1), to);
      this.grab = { panel, near, to }; s.setPointerCapture?.(e.pointerId); s.style.cursor = "grabbing";
    });
    for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => { this.grab = null; });
  }
}
