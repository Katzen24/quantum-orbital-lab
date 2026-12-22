import { css, fieldColour, rgb, seriesColour } from "./colours.js";
import { element, length } from "./format.js";
import { t } from "./i18n.js";

const SVG = "http://www.w3.org/2000/svg";
const GROUND = [0.035, 0.05, 0.085];
const GRID = "#26324a";
const AXIS = "#62718a";

function node(name, attributes, parent) {
  const made = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) made.setAttribute(key, value);
  parent?.append(made);
  return made;
}

const paint = (pixels, at, colour, amount) => {
  for (let c = 0; c < 3; c += 1) pixels[at + c] = 255 * (GROUND[c] + (colour[c] - GROUND[c]) * amount);
  pixels[at + 3] = 255;
};

const fresh = (side, name) => {
  const canvas = element("canvas");
  canvas.width = canvas.height = side;
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", name);
  return canvas;
};

function planeAxes([kind, azimuth]) {
  if (kind === "horizontal") return ["x", "y"];
  const degrees = Math.round((azimuth * 180) / Math.PI);
  return [{ 0: "x", 90: "y" }[degrees] ?? "", "z"];
}

export function planeText([kind, azimuth]) {
  if (kind === "horizontal") return t("Horizontal, z = 0");
  const degrees = Math.round((azimuth * 180) / Math.PI) % 180;
  if (degrees === 0) return t("Vertical, through x and z");
  if (degrees === 90) return t("Vertical, through y and z");
  return t("Vertical, at φ = {degrees}°", { degrees });
}

export function orbitalSection({ arrays }, mode, palette) {
  const side = Math.sqrt(arrays.re.length);
  const canvas = fresh(side, t("Section of the orbital"));
  const pen = canvas.getContext("2d");
  const image = pen.createImageData(side, side);
  for (let i = 0; i < arrays.re.length; i += 1) {
    const size = Math.min(1, Math.hypot(arrays.re[i], arrays.im[i]));
    paint(image.data, 4 * i, fieldColour(mode === "phase" ? "phase" : "sign", palette, arrays.re[i], arrays.im[i]), size ** 0.6);
  }
  pen.putImageData(image, 0, 0);
  return canvas;
}

export function atomSection({ arrays }, groupOf, hidden) {
  const side = Math.sqrt(arrays.strength.length);
  const canvas = fresh(side, t("Section of the atom"));
  const pen = canvas.getContext("2d");
  const image = pen.createImageData(side, side);
  for (let i = 0; i < arrays.strength.length; i += 1) {
    const index = arrays.subshell[i];
    paint(image.data, 4 * i, rgb(seriesColour(groupOf(index))), hidden(index) ? 0 : Math.min(1, arrays.strength[i]) ** 0.75);
  }
  pen.putImageData(image, 0, 0);
  return canvas;
}

export function polarSection({ arrays }, part, mode, palette) {
  const side = 480;
  const canvas = fresh(side, t("Polar outline of the harmonic"));
  const pen = canvas.getContext("2d");
  const half = side / 2;
  const radius = 0.86 * half;
  pen.fillStyle = css(GROUND);
  pen.fillRect(0, 0, side, side);
  pen.strokeStyle = GRID;
  pen.lineWidth = 2;
  for (const share of [0.5, 1]) {
    pen.beginPath();
    pen.arc(half, half, share * radius, 0, 2 * Math.PI);
    pen.stroke();
  }
  const { re, im } = arrays;
  const size = (i) => {
    if (part === "real" || part === "imaginary") return Math.abs(re[i]);
    return Math.hypot(re[i], im[i]);
  };
  const count = re.length;
  let peak = 1e-9;
  for (let i = 0; i < count; i += 1) peak = Math.max(peak, size(i));
  const point = (i) => {
    const angle = (2 * Math.PI * (i % count)) / count;
    const r = (radius * size(i % count)) / peak;
    return [half + r * Math.sin(angle), half - r * Math.cos(angle)];
  };
  for (let i = 0; i < count; i += 1) {
    const colour = css(fieldColour(mode === "phase" ? "phase" : "sign", palette, re[i], im[i]));
    pen.fillStyle = colour;
    pen.strokeStyle = colour;
    pen.lineWidth = 1;
    pen.beginPath();
    pen.moveTo(half, half);
    pen.lineTo(...point(i));
    pen.lineTo(...point(i + 1));
    pen.closePath();
    pen.fill();
    pen.stroke();
  }
  return canvas;
}

export function unrolledMap({ meta, arrays }, mode, palette, faded) {
  const canvas = element("canvas");
  canvas.width = 480;
  canvas.height = 240;
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", t("The sphere unrolled into a flat map"));
  const pen = canvas.getContext("2d");
  const image = pen.createImageData(canvas.width, canvas.height);
  for (let y = 0; y < canvas.height; y += 1) {
    const row = Math.round(((y + 0.5) / canvas.height) * (meta.rows - 1));
    for (let x = 0; x < canvas.width; x += 1) {
      const at = row * meta.columns + Math.floor(((x + 0.5) / canvas.width) * meta.columns);
      const re = arrays.re[at];
      const im = arrays.im[at];
      const strength = mode === "phase" || faded ? Math.min(1, Math.hypot(re, im)) : Math.min(1, Math.abs(re));
      paint(image.data, 4 * (y * canvas.width + x), fieldColour(mode, palette, re, im), strength ** 0.7);
    }
  }
  pen.putImageData(image, 0, 0);
  return canvas;
}

function ticks(limit, rootScale) {
  if (rootScale) return [0, 0.1, 0.5, 1, 2, 5, 10, 20, 40].filter((value) => value <= limit);
  const step = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200].find((s) => limit / s <= 5) ?? limit / 4;
  return Array.from({ length: Math.floor(limit / step + 1e-9) + 1 }, (_, i) => i * step);
}

export function radialChart(host, { radii, series, rootScale = false, marker = null, reach = null }) {
  const width = Math.max(90, host.clientWidth);
  const height = Math.max(90, host.clientHeight);
  const pad = { left: 6, right: 8, top: 16, bottom: 34 };
  const limit = reach ?? radii[radii.length - 1];
  const top = Math.max(...series.flatMap(({ values }) => values)) || 1;
  const inner = width - pad.left - pad.right;
  const floor = height - pad.bottom;
  const position = (r) => pad.left + inner * (rootScale ? Math.sqrt(r / limit) : r / limit);
  const level = (v) => floor - (floor - pad.top) * (v / top);
  const svg = node("svg", { width, height, viewBox: `0 0 ${width} ${height}`, role: "img", "aria-label": t("Radial distribution") });
  let last = -Infinity;
  for (const value of ticks(limit, rootScale)) {
    const x = position(value);
    node("line", { x1: x, x2: x, y1: pad.top, y2: floor, stroke: GRID }, svg);
    if (x - last < 24) continue;
    last = x;
    const anchor = value === 0 ? "start" : x > width - 20 ? "end" : "middle";
    node("text", { x, y: floor + 14, "text-anchor": anchor }, svg).textContent = `${value}`;
  }
  const title = node("text", { x: width / 2, y: height - 4, "text-anchor": "middle" }, svg);
  title.textContent = rootScale ? t("distance from the nucleus, a₀ (square-root scale)") : t("distance from the nucleus, a₀");
  if (width < 260) title.textContent = t("distance, a₀");
  node("line", { x1: pad.left, x2: width - pad.right, y1: floor, y2: floor, stroke: AXIS }, svg);
  for (const { colour, values } of series) {
    const drawn = values.filter((_, i) => radii[i] <= limit * 1.001);
    const path = drawn.map((v, i) => `${i ? "L" : "M"}${position(radii[i]).toFixed(1)} ${level(v).toFixed(1)}`).join("");
    const end = position(radii[drawn.length - 1]);
    node("path", { d: `${path}L${end} ${floor}Z`, fill: colour, opacity: 0.16 }, svg);
    node("path", { d: path, fill: "none", stroke: colour, "stroke-width": 2, "stroke-linejoin": "round" }, svg);
  }
  if (marker) {
    const x = position(marker.at);
    node("line", { x1: x, x2: x, y1: pad.top, y2: floor, stroke: "#e8edf5", "stroke-dasharray": "3 3" }, svg);
    node("text", { x, y: 11, "text-anchor": x > width - 60 ? "end" : "middle" }, svg).textContent = marker.label;
  }
  const cursor = node("line", { y1: pad.top, y2: floor, stroke: "#e8edf5", visibility: "hidden" }, svg);
  const tip = element("div", undefined, "tip");
  tip.hidden = true;
  host.replaceChildren(svg, tip);
  svg.addEventListener("pointermove", (event) => {
    const x = event.clientX - svg.getBoundingClientRect().left;
    let index = radii.findIndex((r) => position(r) >= x);
    if (index < 0) index = radii.length - 1;
    const at = position(radii[index]);
    cursor.setAttribute("x1", at);
    cursor.setAttribute("x2", at);
    cursor.setAttribute("visibility", "visible");
    const rows = series
      .filter(({ values }) => values[index] > top * 1e-3)
      .map(({ colour, label, values }) => {
        const row = element("div");
        const key = element("i");
        key.style.background = colour;
        row.append(key, `${label} ${values[index].toPrecision(3)}`);
        return row;
      });
    tip.replaceChildren(element("div", `r = ${radii[index].toFixed(2)} a₀`), ...rows);
    tip.hidden = false;
    const right = at > width / 2;
    tip.style.left = right ? "auto" : `${at + 10}px`;
    tip.style.right = right ? `${width - at + 10}px` : "auto";
  });
  svg.addEventListener("pointerleave", () => {
    tip.hidden = true;
    cursor.setAttribute("visibility", "hidden");
  });
}

export function squareFrame(canvas, plane, halfWidth, describe) {
  const [across, up] = planeAxes(plane);
  const box = element("div", undefined, "square");
  const tip = element("div", undefined, "tip");
  tip.hidden = true;
  const upName = element("i", up, "axis-up");
  const acrossName = element("i", across, "axis-across");
  box.append(canvas, upName, acrossName, tip);
  if (halfWidth) box.append(element("small", t("{size} a₀ wide", { size: length(2 * halfWidth) }), "width"));
  if (describe) {
    const side = canvas.width;
    canvas.addEventListener("pointermove", (event) => {
      const area = canvas.getBoundingClientRect();
      const x = (event.clientX - area.left) / area.width;
      const y = (event.clientY - area.top) / area.height;
      const at = Math.min(side - 1, Math.floor(y * side)) * side + Math.min(side - 1, Math.floor(x * side));
      const distance = halfWidth * Math.hypot(2 * x - 1, 1 - 2 * y);
      tip.textContent = describe(at, distance);
      tip.hidden = false;
    });
    canvas.addEventListener("pointerleave", () => {
      tip.hidden = true;
    });
  }
  return box;
}
