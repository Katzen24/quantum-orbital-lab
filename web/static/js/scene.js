import * as THREE from "../vendor/three.bundle.min.js";
import { palettes } from "./boot.js";
import { NEUTRAL } from "./colours.js";
import { pointsFragment, pointsVertex, surfaceFragment, surfaceVertex } from "./shaders.js";

const COLOUR_MODES = { sign: 0, value: 1, phase: 2 };
const HOME = new THREE.Vector3(1.15, -3.1, 1.35);
const MORPH_MS = 650;
const APPEAR_MS = 1600;
const REPLAY_MS = 9000;
const SWAY = 0.55;
const SWAY_PERIOD = 15;
const ease = (t) => (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2);

export const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const pair = (re, im) => {
  const data = new Float32Array(2 * re.length);
  for (let i = 0; i < re.length; i += 1) {
    data[2 * i] = re[i];
    data[2 * i + 1] = im[i];
  }
  return new THREE.BufferAttribute(data, 2);
};

function gridIndices(rows, columns) {
  const indices = new Uint32Array(6 * (rows - 1) * columns);
  let at = 0;
  for (let i = 0; i + 1 < rows; i += 1) {
    for (let j = 0; j < columns; j += 1) {
      const next = (j + 1) % columns;
      const a = i * columns + j;
      const b = (i + 1) * columns + j;
      const c = (i + 1) * columns + next;
      const d = i * columns + next;
      indices.set([a, b, c, a, c, d], at);
      at += 6;
    }
  }
  return indices;
}

function axisLabel(text) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 64;
  const pen = canvas.getContext("2d");
  pen.font = "italic 46px Cambria, Georgia, serif";
  pen.textAlign = "center";
  pen.textBaseline = "middle";
  pen.fillStyle = "#fff";
  pen.fillText(text, 32, 32);
  const material = new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(canvas), depthTest: false });
  const sprite = new THREE.Sprite(material);
  sprite.scale.setScalar(0.13);
  return sprite;
}

function buildAxes() {
  const group = new THREE.Group();
  const reach = 1.12;
  const ends = [new THREE.Vector3(reach, 0, 0), new THREE.Vector3(0, reach, 0), new THREE.Vector3(0, 0, reach)];
  const material = new THREE.LineBasicMaterial({ transparent: true, opacity: 0.55 });
  for (const [index, end] of ends.entries()) {
    const geometry = new THREE.BufferGeometry().setFromPoints([end.clone().negate(), end]);
    const label = axisLabel("xyz"[index]);
    label.position.copy(end).multiplyScalar(1.07);
    group.add(new THREE.Line(geometry, material), label);
  }
  return group;
}

function buildCutFrame() {
  const corners = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ].map(([x, y]) => new THREE.Vector3(1.08 * x, 1.08 * y, 0));
  const edge = new THREE.LineLoop(
    new THREE.BufferGeometry().setFromPoints(corners),
    new THREE.LineBasicMaterial({ color: "#ffffff", transparent: true, opacity: 0.8 }),
  );
  const pane = new THREE.Mesh(
    new THREE.PlaneGeometry(2.16, 2.16),
    new THREE.MeshBasicMaterial({
      color: "#9fc3ff",
      transparent: true,
      opacity: 0.16,
      side: THREE.DoubleSide,
      depthWrite: false,
    }),
  );
  const group = new THREE.Group();
  group.add(edge, pane);
  group.visible = false;
  return group;
}

export class Stage {
  constructor(canvas) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(36, 1, 0.05, 50);
    this.camera.up.set(0, 0, 1);
    this.flat = new THREE.OrthographicCamera(-1, 1, 1, -1, -20, 20);
    this.controls = new THREE.OrbitControls(this.camera, canvas);
    this.controls.enableDamping = true;
    this.controls.minDistance = 0.4;
    this.controls.maxDistance = 12;
    this.controls.addEventListener("change", () => {
      this.draw();
      if (!this.following) this.onMove?.();
    });
    this.controls.addEventListener("start", () => this.rest(Infinity));
    this.controls.addEventListener("end", () => this.rest(5000));
    this.restUntil = 0;
    this.content = new THREE.Group();
    this.axes = buildAxes();
    this.cutFrame = buildCutFrame();
    this.scene.add(this.content, this.axes, this.cutFrame);
    this.tiles = [];
    this.extent = 1;
    this.uniforms = {
      positive: { value: new THREE.Color() },
      negative: { value: new THREE.Color() },
      neutral: { value: new THREE.Color(NEUTRAL) },
      colourMode: { value: 0 },
      cut: { value: false },
      nodes: { value: false },
      blend: { value: 1 },
      swing: { value: 1 },
      rest: { value: 0 },
      size: { value: 6 },
      opacity: { value: 0.6 },
      reach: { value: 1 },
      stretch: { value: false },
      grouped: { value: false },
      groups: { value: Array.from({ length: 19 }, () => new THREE.Vector4(1, 1, 1, 1)) },
    };
    this.surfaceMaterial = new THREE.ShaderMaterial({
      uniforms: this.uniforms,
      vertexShader: surfaceVertex,
      fragmentShader: surfaceFragment,
      side: THREE.DoubleSide,
    });
    this.pointsMaterial = new THREE.ShaderMaterial({
      uniforms: this.uniforms,
      vertexShader: pointsVertex,
      fragmentShader: pointsFragment,
      transparent: true,
      depthWrite: false,
    });
    this.resetCamera();
    new ResizeObserver(() => this.resize()).observe(canvas.parentElement);
    this.resize();
    this.tick = this.tick.bind(this);
    requestAnimationFrame(this.tick);
  }

  resetCamera() {
    this.camera.position.copy(HOME).multiplyScalar(1.16);
    this.controls.target.set(0, 0, 0);
    this.controls.update();
    this.draw();
  }

  rest(time) {
    this.restUntil = performance.now() + time;
    this.onRest?.(this.restUntil);
  }

  follow(other) {
    this.following = true;
    this.camera.position.copy(other.camera.position);
    this.controls.target.copy(other.controls.target);
    this.controls.update();
    this.following = false;
  }

  resize() {
    const { clientWidth: width, clientHeight: height } = this.canvas.parentElement;
    if (!width || !height) return;
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.setSize(width, height, false);
    this.shape(width / height);
    this.render();
    this.onResize?.();
  }

  shape(aspect) {
    this.camera.aspect = aspect;
    this.camera.fov = aspect >= 1 ? 36 : 2 * Math.atan(Math.tan(Math.PI / 10) / aspect) * (180 / Math.PI);
    this.camera.updateProjectionMatrix();
    if (this.tiles.length) {
      const { width, height } = this.tileArea;
      const half = Math.max(height / 2, width / 2 / aspect);
      Object.assign(this.flat, { left: -half * aspect, right: half * aspect, top: half, bottom: -half });
      this.flat.updateProjectionMatrix();
    }
  }

  clear() {
    this.content.traverse((node) => node.geometry?.dispose());
    this.content.clear();
    this.content.scale.setScalar(1);
    this.tiles = [];
    this.replay = null;
    this.morph = null;
    this.current = null;
    this.uniforms.blend.value = 1;
    this.uniforms.rest.value = 0;
    this.uniforms.swing.value = 1;
    this.uniforms.grouped.value = false;
    this.uniforms.stretch.value = false;
  }

  geometry({ meta, arrays }) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(arrays.positions, 3));
    if (arrays.normals) geometry.setAttribute("normal", new THREE.BufferAttribute(arrays.normals, 3));
    if (arrays.re) geometry.setAttribute("field", pair(arrays.re, arrays.im));
    if (arrays.subshell) geometry.setAttribute("subshell", new THREE.BufferAttribute(arrays.subshell, 1));
    if (meta.kind === "grid") {
      geometry.setIndex(new THREE.BufferAttribute(gridIndices(meta.rows, meta.columns), 1));
    } else if (arrays.indices) {
      geometry.setIndex(new THREE.BufferAttribute(arrays.indices, 1));
    }
    return geometry;
  }

  prepare(data) {
    const { positions, normals, re, im } = data.arrays;
    const before = this.current;
    const geometry = this.geometry(data);
    const alike =
      before && before.meta.kind === data.meta.kind && before.meta.kind !== "mesh" && before.arrays.positions.length === positions.length;
    this.clear();
    if (!calm && alike) {
      const ratio = data.meta.extent / before.meta.extent;
      geometry.setAttribute(
        "oldPosition",
        new THREE.BufferAttribute(before.arrays.positions.map((v) => v * ratio), 3),
      );
      if (normals) geometry.setAttribute("oldNormal", new THREE.BufferAttribute(before.arrays.normals, 3));
      if (re && before.arrays.re) geometry.setAttribute("oldField", pair(before.arrays.re, before.arrays.im));
      else if (re) geometry.setAttribute("oldField", pair(re, im));
      this.uniforms.blend.value = 0;
      this.morph = { start: performance.now() };
    } else if (!calm) {
      this.morph = { start: performance.now(), grow: true };
    }
    this.current = data;
    return { geometry, alike };
  }

  showSurface(data, { rest = 0, wireframe = false } = {}) {
    const { geometry } = this.prepare(data);
    const mesh = new THREE.Mesh(geometry, this.surfaceMaterial);
    mesh.frustumCulled = false;
    this.content.add(mesh);
    if (wireframe) {
      const material = new THREE.MeshBasicMaterial({ color: "#000", wireframe: true, transparent: true, opacity: 0.22 });
      const lines = new THREE.Mesh(geometry, material);
      lines.scale.setScalar(1.001);
      this.content.add(lines);
      this.morph = null;
      this.uniforms.blend.value = 1;
    }
    this.uniforms.rest.value = rest;
    this.setExtent(data.meta.extent);
  }

  showPoints(data) {
    const { geometry, alike } = this.prepare(data);
    const points = new THREE.Points(geometry, this.pointsMaterial);
    points.frustumCulled = false;
    this.content.add(points);
    this.points = points;
    this.pointCount = data.meta.points;
    this.uniforms.grouped.value = Boolean(data.arrays.subshell);
    this.uniforms.opacity.value = Math.min(0.95, 0.5 + 9000 / data.meta.points);
    if (!alike && !calm) {
      this.morph = null;
      this.replay = { points, start: performance.now(), length: APPEAR_MS };
    }
    this.setExtent(data.meta.extent);
    this.setPointSize();
  }

  setPointSize() {
    const density = Math.min(1.5, Math.max(0.65, Math.cbrt(60000 / (this.pointCount || 60000))));
    const buffer = this.renderer.getDrawingBufferSize(new THREE.Vector2());
    this.uniforms.size.value = 0.0205 * density * Math.min(buffer.x, buffer.y);
  }

  setExtent(extent) {
    this.extent = extent;
    this.uniforms.reach.value = extent;
    this.content.scale.setScalar(1 / extent);
    this.draw();
  }

  showCutFrame(plane) {
    this.cutFrame.visible = Boolean(plane) && !this.tiles.length;
    if (plane) {
      const [kind, azimuth] = plane;
      this.cutFrame.rotation.set(kind === "horizontal" ? 0 : Math.PI / 2, 0, kind === "horizontal" ? 0 : azimuth, "ZXY");
    }
    this.draw();
  }

  showTiles(items, rows) {
    this.clear();
    this.tileArea = { width: 2 * rows - 0.6, height: 1.22 * rows + 0.35 };
    for (const { degree, order, data } of items) {
      const mesh = new THREE.Mesh(this.geometry(data), this.surfaceMaterial);
      mesh.frustumCulled = false;
      const holder = new THREE.Group();
      holder.position.set(order, 1.22 * ((rows - 1) / 2 - degree) + 0.08, 0);
      mesh.scale.setScalar(0.46);
      holder.add(mesh);
      this.content.add(holder);
      this.tiles.push({ degree, order, holder });
    }
    this.extent = 1;
    this.shape(this.camera.aspect);
    this.draw();
  }

  tileScreenPositions() {
    const { clientWidth: width, clientHeight: height } = this.canvas.parentElement;
    const { right, top } = this.flat;
    return this.tiles.map(({ degree, order, holder }) => ({
      degree,
      order,
      x: ((holder.position.x / right + 1) / 2) * width,
      y: ((1 - (holder.position.y - 0.6) / top) / 2) * height,
    }));
  }

  tileAt(clientX, clientY) {
    const box = this.canvas.getBoundingClientRect();
    const x = (((clientX - box.left) / box.width) * 2 - 1) * this.flat.right;
    const y = (1 - ((clientY - box.top) / box.height) * 2) * this.flat.top;
    return this.tiles.find(({ holder }) => Math.hypot(holder.position.x - x, holder.position.y - y) < 0.48);
  }

  setColours(mode, palette) {
    const [positive, negative] = palettes[palette];
    this.uniforms.positive.value.set(positive);
    this.uniforms.negative.value.set(negative);
    this.uniforms.colourMode.value = COLOUR_MODES[mode];
    this.draw();
  }

  setGroups(colours, visible) {
    colours.forEach((hex, index) => {
      const colour = new THREE.Color(hex);
      this.uniforms.groups.value[index].set(colour.r, colour.g, colour.b, visible[index] ? 1 : 0);
    });
    this.draw();
  }

  setOptions({ cut = false, nodes = false, stretch = false, axes, spin, oscillate = false }) {
    this.uniforms.cut.value = cut;
    this.uniforms.nodes.value = nodes;
    this.uniforms.stretch.value = stretch;
    this.axes.visible = axes && !this.tiles.length;
    this.spin = spin;
    this.controls.enableZoom = !this.tiles.length;
    this.controls.enablePan = !this.tiles.length;
    this.oscillate = oscillate;
    if (!oscillate) this.uniforms.swing.value = 1;
    this.draw();
  }

  startReplay() {
    if (this.points) {
      this.replay = { points: this.points, start: performance.now(), length: REPLAY_MS, counted: true };
    }
  }

  tick(now) {
    requestAnimationFrame(this.tick);
    const seconds = Math.min(0.1, (now - (this.last ?? now)) / 1000);
    this.last = now;
    if (this.canvas.offsetParent === null) return;
    this.controls.autoRotate = this.spin && !this.driven && now > this.restUntil;
    this.turned = (this.turned ?? 0) + (this.controls.autoRotate ? seconds : 0);
    const pace = (2 * Math.PI) / SWAY_PERIOD;
    this.controls.autoRotateSpeed = this.uniforms.cut.value
      ? (SWAY * pace * Math.cos(this.turned * pace) * 60) / (2 * Math.PI)
      : 1.1;
    this.controls.update(seconds);
    if (this.morph) {
      const t = Math.min(1, (now - this.morph.start) / MORPH_MS);
      if (this.morph.grow) this.content.scale.setScalar((0.82 + 0.18 * ease(t)) / this.extent);
      else this.uniforms.blend.value = ease(t);
      if (t >= 1) this.morph = null;
      this.dirty = true;
    }
    if (this.oscillate) {
      this.uniforms.swing.value = Math.cos(now / 420);
      this.dirty = true;
    }
    if (this.replay) {
      const progress = Math.min(1, (now - this.replay.start) / this.replay.length);
      const count = Math.ceil(this.pointCount ** progress);
      this.replay.points.geometry.setDrawRange(0, progress < 1 ? count : Infinity);
      if (this.replay.counted) this.onReplay?.(progress < 1 ? count : null);
      if (progress >= 1) this.replay = null;
      this.dirty = true;
    }
    if (this.dirty) this.render();
  }

  draw() {
    this.dirty = true;
  }

  render() {
    this.dirty = false;
    let camera = this.camera;
    if (this.tiles.length) {
      const turn = this.camera.quaternion.clone().invert();
      for (const { holder } of this.tiles) holder.quaternion.copy(turn);
      camera = this.flat;
    }
    this.renderer.render(this.scene, camera);
    this.onRender?.();
  }

  halfHeightAtCentre() {
    const distance = this.camera.position.distanceTo(this.controls.target);
    return distance * Math.tan((this.camera.fov * Math.PI) / 360) * this.extent;
  }

  finish() {
    if (this.morph) {
      this.uniforms.blend.value = 1;
      if (!this.tiles.length) this.setExtent(this.extent);
      this.morph = null;
    }
    if (this.replay) {
      this.replay.points.geometry.setDrawRange(0, Infinity);
      this.replay = null;
      this.onReplay?.(null);
    }
  }

  snapshot(scale) {
    this.finish();
    const { clientWidth: width, clientHeight: height } = this.canvas.parentElement;
    const ratio = this.renderer.getPixelRatio();
    this.renderer.setPixelRatio(scale);
    this.renderer.setSize(width, height, false);
    this.setPointSize();
    this.render();
    const copy = document.createElement("canvas");
    copy.width = this.canvas.width;
    copy.height = this.canvas.height;
    copy.getContext("2d").drawImage(this.canvas, 0, 0);
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(width, height, false);
    this.setPointSize();
    this.render();
    return copy;
  }
}
