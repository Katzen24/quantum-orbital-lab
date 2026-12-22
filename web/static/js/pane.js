import { latestOnly } from "./api.js";
import { elements, limits, palettes } from "./boot.js";
import { NEUTRAL, phaseRamp, seriesColour } from "./colours.js";
import { colourMode, groupIndex, groupLabel, loadSection, loadView, needsPhase, pictureKey } from "./data.js";
import { element, length, orbitalName, signed, symbol } from "./format.js";
import { t } from "./i18n.js";
import { atomSection, orbitalSection, planeText, polarSection, radialChart, squareFrame, unrolledMap } from "./plots.js";
import { Stage } from "./scene.js";
import { targetSubshell } from "./state.js";

const LEVEL_TITLES = {
  caution: (name) => t("Take this simulation of {name} with caution", { name }),
  unreliable: (name) => t("This simulation of {name} is probably wrong", { name }),
};

export const chosenElement = (state) => (state.mode === "atoms" ? elements[state.atoms.z - 1] : null);
export const isWholeAtom = (state) => state.mode === "atoms" && state.atoms.target === "whole";

export function viewTitle(state) {
  const title = element("span");
  if (state.mode === "harmonics") {
    const h = state.harmonics;
    if (h.view === "table") title.append(t("Harmonics up to l = {rows}", { rows: h.rows }));
    else if (h.terms.length > 1) title.append(t("Mix of {n} harmonics", { n: h.terms.length }));
    else title.append(t("Harmonic"), " ", symbol("Y", h.terms[0].l, signed(h.terms[0].m)));
  } else if (state.mode === "hydrogen") {
    const { n, l, m, z, basis } = state.hydrogen;
    title.append(z === 1 ? `${t("Hydrogen")} ` : `${t("One electron, Z = {z}", { z })}, `, orbitalName(n, l, m, basis));
  } else {
    title.append(chosenElement(state).name);
    if (!isWholeAtom(state)) {
      const { n, l } = targetSubshell(state.atoms);
      title.append(", ", orbitalName(n, l, state.atoms.m, "real"));
    }
  }
  return title;
}

export class Pane {
  constructor(viewports, plots, { onActivate, onPick, onChange }) {
    this.hidden = new Set();
    this.run = latestOnly();
    this.onChange = onChange;
    this.box = element("div", undefined, "viewport");
    this.canvas = element("canvas");
    this.canvas.setAttribute("aria-label", t("3D view. Drag to turn, scroll or pinch to zoom."));
    this.warning = element("details", undefined, "warning");
    this.warning.setAttribute("role", "status");
    this.head = element("div", undefined, "view-title");
    this.labels = element("div", undefined, "labels");
    this.legend = element("div", undefined, "legend");
    this.scale = element("div", undefined, "scale");
    this.caption = element("p", undefined, "caption");
    this.problem = element("div", undefined, "problem");
    this.problem.setAttribute("role", "alert");
    this.problem.hidden = true;
    const foot = element("div", undefined, "view-foot");
    foot.append(this.legend, this.scale, this.caption);
    this.view = element("div", undefined, "view");
    this.view.append(this.canvas, this.labels, this.head, foot, this.problem);
    this.box.append(this.warning, this.view);
    viewports.append(this.box);
    this.plots = element("div", undefined, "plot-row");
    plots.append(this.plots);
    this.stage = new Stage(this.canvas);
    this.stage.onRender = () => this.overlay();
    this.stage.onResize = () => this.stage.setPointSize();
    this.stage.onReplay = (count) => this.showCaption(count);
    this.box.addEventListener("pointerdown", (event) => {
      this.pressed = [event.clientX, event.clientY];
      onActivate(this);
    });
    this.canvas.addEventListener("pointerup", (event) => {
      if (!this.pressed || Math.hypot(event.clientX - this.pressed[0], event.clientY - this.pressed[1]) > 5) return;
      const tile = this.stage.tileAt(event.clientX, event.clientY);
      if (tile) onPick(this, tile);
    });
    new ResizeObserver(() => this.drawChart()).observe(this.plots);
  }

  async load(state) {
    this.box.dataset.busy = "true";
    const key = pictureKey(state);
    const wanted = structuredClone(state);
    try {
      const known = this.key === key ? this.result : null;
      const result = await this.run((signal) => loadView(wanted, known, signal));
      if (!result) return;
      this.state = state;
      this.result = result;
      if (!known) this.draw();
      this.key = key;
      this.problem.hidden = true;
    } catch (error) {
      this.stage.clear();
      this.stage.draw();
      this.result = null;
      this.key = null;
      this.plots.replaceChildren();
      this.problem.textContent = error.message;
      this.problem.hidden = false;
    }
    this.present(state);
    this.box.dataset.busy = "false";
    this.onChange(this);
  }

  draw() {
    const { items, picture } = this.result;
    const h = this.state.harmonics;
    if (items) this.stage.showTiles(items, h.rows + 1);
    else if (["points", "atom"].includes(picture.meta.kind)) this.stage.showPoints(picture);
    else this.stage.showSurface(picture, { wireframe: this.state.mode === "harmonics" && h.wireframe });
    this.meshLines = h.wireframe;
  }

  present(state) {
    this.state = state;
    this.showWarning();
    this.head.replaceChildren(viewTitle(state));
    if (!this.result) return;
    const { mode } = state;
    const own = state[mode];
    const h = state.harmonics;
    const single = mode === "harmonics" && h.view === "single";
    if (single && this.meshLines !== h.wireframe) this.draw();
    const vibrate = single && h.shape === "relief" && h.oscillate;
    this.stage.uniforms.rest.value = vibrate ? 1 / (1 + h.relief) : 0;
    this.stage.setColours(colourMode(state), state.view.palette);
    this.stage.setOptions({
      ...state.view,
      cut: mode !== "harmonics" && own.cut,
      stretch: isWholeAtom(state) && own.stretch,
      nodes: single && h.shape !== "lobes",
      oscillate: vibrate,
    });
    if (isWholeAtom(state)) {
      const { subshells } = this.result.info;
      this.stage.setGroups(
        subshells.map((s) => seriesColour(groupIndex(s, own.colour))),
        subshells.map((s) => !this.hidden.has(s.label)),
      );
    }
    this.showLegend();
    this.showCaption();
    this.drawPlots();
  }

  get extent() {
    const measured = this.result?.picture && this.state.mode !== "harmonics";
    return measured ? this.result.picture.meta.extent : null;
  }

  async setExtent(shared) {
    const { result, state } = this;
    if (!result?.picture) return;
    const extent = shared ?? result.picture.meta.extent;
    this.stage.setExtent(extent);
    this.reach = shared;
    this.drawChart();
    if (!result.section || state.mode === "harmonics" || result.halfWidth === extent) return;
    const section = await loadSection(state, extent).catch(() => null);
    if (!section || this.result !== result || this.reach !== shared) return;
    Object.assign(result, { section, halfWidth: extent });
    this.drawPlots();
  }

  showWarning() {
    const chosen = chosenElement(this.state);
    const level = chosen?.level ?? "ok";
    this.box.dataset.level = level;
    this.warning.hidden = level === "ok";
    if (level === "ok") {
      this.warned = null;
      return;
    }
    if (this.warned === chosen.symbol) return;
    this.warned = chosen.symbol;
    const summary = element("summary");
    summary.dataset.why = t("Why?");
    summary.dataset.hide = t("Hide");
    summary.append(element("b", "!", "sign"), element("strong", LEVEL_TITLES[level](chosen.name.toLowerCase())));
    const list = element("ul");
    list.append(...chosen.reasons.map((reason) => element("li", reason)));
    this.warning.className = `warning ${level}`;
    this.warning.replaceChildren(summary, list);
    this.warning.open = this.box.clientWidth > 620 && this.box.clientHeight > 380;
  }

  visibleGroups() {
    const { colour } = this.state.atoms;
    const shown = this.result.info.subshells.filter((s) => !this.hidden.has(s.label));
    return [...new Set(shown.map((s) => groupIndex(s, colour)))].sort((a, b) => a - b);
  }

  showLegend() {
    const { state, result } = this;
    const entry = (colour, text) => {
      const item = element("span");
      const swatch = element("i", undefined, "swatch");
      swatch.style.background = colour;
      item.append(swatch, text);
      return item;
    };
    const ramp = (background, low, high) => {
      const item = element("span");
      const bar = element("i", undefined, "ramp");
      bar.style.background = background;
      item.append(low, bar, high);
      return item;
    };
    const show = (title, ...entries) => this.legend.replaceChildren(element("b", title), ...entries);
    if (isWholeAtom(state)) {
      const { colour } = state.atoms;
      const title = colour === "type" ? t("Colour shows the type of orbital") : t("Colour shows the shell");
      show(title, ...this.visibleGroups().map((i) => entry(seriesColour(i), groupLabel(i, colour))));
      return;
    }
    const [positive, negative] = palettes[state.view.palette];
    const mode = colourMode(state);
    if (mode === "phase") show(t("Colour shows the phase of the wave"), ramp(phaseRamp(), "0", "2π"));
    else if (mode === "value") {
      const peak = result.picture?.meta.peak;
      const signedPeak = peak && !needsPhase(state.harmonics) ? peak.toFixed(3) : null;
      const gradient = `linear-gradient(90deg, ${negative}, ${NEUTRAL}, ${positive})`;
      show(t("Colour shows the value"), ramp(gradient, signedPeak ? `−${signedPeak}` : t("lowest"), signedPeak ?? t("highest")));
    } else show(t("Colour shows the sign of the wave"), entry(positive, t("Positive")), entry(negative, t("Negative")));
  }

  showCaption(measured) {
    const { state, result } = this;
    if (!result) return;
    if (state.mode === "harmonics") {
      const h = state.harmonics;
      if (h.view === "table") this.caption.textContent = t("Tap a shape to open it. They all turn together.");
      else {
        this.caption.textContent = {
          lobes: t("The farther from the centre, the stronger the wave in that direction."),
          relief: t(
            "The wave pushes the sphere out where it is positive and in where it is negative. Black lines mark zero.",
          ),
          sphere: t("The wave painted on a sphere. Black lines mark zero."),
        }[h.shape];
        if (h.oscillate && h.shape === "relief" && h.terms.length > 1) {
          const note = t("The whole mix vibrates at one shared speed, which a real drop would not do.");
          this.caption.textContent += ` ${note}`;
        }
      }
      return;
    }
    if (measured) {
      this.caption.textContent = t("{n} measurements of where an electron is.", { n: measured.toLocaleString("en-US") });
      return;
    }
    const { meta } = result.picture;
    const inside = state.mode === "hydrogen" ? state.hydrogen.probability : 90;
    const parts = [
      meta.kind === "mesh"
        ? t("The electron is inside this surface {inside}% of the time.", { inside })
        : t("Each dot is one simulated measurement of an electron. {n} dots.", { n: meta.points.toLocaleString("en-US") }),
    ];
    if (isWholeAtom(state) && state.atoms.stretch) parts.push(t("The inner shells are enlarged."));
    this.caption.textContent = parts.join(" ");
  }

  overlay() {
    const { state, stage } = this;
    if (!state) return;
    this.scale.hidden = !this.result?.picture || state.mode === "harmonics" || (isWholeAtom(state) && state.atoms.stretch);
    if (!this.scale.hidden) {
      const perPixel = (2 * stage.halfHeightAtCentre()) / this.view.clientHeight;
      const target = 100 * perPixel;
      const power = 10 ** Math.floor(Math.log10(target));
      const size = [5, 2, 1].map((s) => s * power).find((s) => s <= target);
      const bar = element("b");
      bar.style.width = `${size / perPixel}px`;
      this.scale.replaceChildren(bar, `${Number(size.toPrecision(1))} a₀ (${length((size * limits.bohrPm) / 1000)} nm)`);
    }
    const places = stage.tiles.length ? stage.tileScreenPositions() : [];
    const layout = JSON.stringify(places);
    if (layout === this.labelled) return;
    this.labelled = layout;
    this.labels.replaceChildren(
      ...places.map(({ degree, order, x, y }) => {
        const label = symbol("Y", degree, signed(order));
        label.style.left = `${x}px`;
        label.style.top = `${y}px`;
        return label;
      }),
    );
  }

  figure(title, note, ...content) {
    const box = element("figure");
    const head = element("figcaption");
    head.append(element("b", title), element("span", note));
    box.append(head, ...content);
    return box;
  }

  sectionCanvas() {
    const { state, result } = this;
    const { palette } = state.view;
    if (state.mode === "harmonics") return polarSection(result.section, state.harmonics.part, colourMode(state), palette);
    if (!isWholeAtom(state)) return orbitalSection(result.section, colourMode(state), palette);
    const { subshells } = result.info;
    const { colour } = state.atoms;
    return atomSection(
      result.section,
      (index) => groupIndex(subshells[index], colour),
      (index) => this.hidden.has(subshells[index].label),
    );
  }

  drawPlots() {
    const { state, result } = this;
    if (!result?.section) {
      this.plots.replaceChildren();
      this.chart = null;
      return;
    }
    const { plane } = result.section.meta;
    const { arrays } = result.section;
    let describe = null;
    if (state.mode !== "harmonics") {
      describe = isWholeAtom(state)
        ? (at, distance) => t("{shell} leads here, {r} a₀ from the nucleus", { shell: result.info.subshells[arrays.subshell[at]].label, r: this.drawnDistance(distance) })
        : (at, distance) => t("{share}% of the peak, r = {r} a₀", { share: Math.round(100 * Math.hypot(arrays.re[at], arrays.im[at])), r: length(distance) });
    }
    const canvas = this.sectionCanvas();
    canvas.addEventListener("pointerenter", () => this.stage.showCutFrame(plane));
    canvas.addEventListener("pointerleave", () => this.stage.showCutFrame(null));
    const warped = isWholeAtom(state) && state.atoms.stretch;
    const width = state.mode === "harmonics" || warped ? null : result.halfWidth;
    const frame = squareFrame(canvas, plane, result.halfWidth, describe);
    if (!width) frame.querySelector(".width")?.remove();
    const section = this.figure(t("Cut through the centre"), planeText(plane), frame);
    this.chart = element("div", undefined, "chart");
    if (state.mode === "harmonics") {
      const h = state.harmonics;
      const axis = element("p", undefined, "axis-note");
      axis.append(element("span", "φ = 0"), element("span", t("north pole on top")), element("span", "2π"));
      const map = element("div", undefined, "map");
      map.append(unrolledMap(result.picture, colourMode(state), state.view.palette, needsPhase(h)), axis);
      this.chart = null;
      this.plots.replaceChildren(section, this.figure(t("The sphere, unrolled"), t("Like a map of the Earth"), map));
      return;
    }
    this.plots.replaceChildren(section, this.figure(t("Distance from the nucleus"), t("Higher means more likely"), this.chart));
    this.drawChart();
  }

  drawnDistance(distance) {
    const { stretch } = this.state.atoms;
    const real = stretch ? distance ** 2 / this.result.halfWidth : distance;
    return length(real);
  }

  drawChart() {
    if (!this.chart?.isConnected || !this.chart.clientWidth || !this.result?.info) return;
    const { info } = this.result;
    if (this.state.mode === "hydrogen") {
      radialChart(this.chart, {
        radii: info.radii,
        series: [{ label: t("probability per a₀"), colour: seriesColour(0), values: info.density }],
        marker: { at: info.mean_radius, label: t("average") },
        reach: this.reach,
      });
      return;
    }
    const { atoms } = this.state;
    const groups = new Map();
    const only = atoms.target === "whole" ? null : atoms.target;
    for (const subshell of info.subshells) {
      if (only ? subshell.label !== only : this.hidden.has(subshell.label)) continue;
      const index = groupIndex(subshell, atoms.colour);
      const values = groups.get(index) ?? new Array(info.radii.length).fill(0);
      subshell.density.forEach((v, i) => {
        values[i] += v;
      });
      groups.set(index, values);
    }
    const series = [...groups.entries()]
      .sort(([a], [b]) => a - b)
      .map(([index, values]) => ({
        label: only ? t("{shell} electrons", { shell: only }) : groupLabel(index, atoms.colour),
        colour: seriesColour(index),
        values,
      }));
    if (series.length) radialChart(this.chart, { radii: info.radii, series, rootScale: true, reach: this.reach });
    else this.chart.replaceChildren();
  }

  image({ transparent = false } = {}) {
    const picture = this.stage.snapshot(3);
    const copy = element("canvas");
    copy.width = picture.width;
    copy.height = picture.height;
    const pen = copy.getContext("2d");
    if (!transparent) {
      const { width, height } = copy;
      const glow = pen.createRadialGradient(width / 2, height / 2, 0, width / 2, height / 2, 0.62 * Math.max(width, height));
      glow.addColorStop(0, "#182234");
      glow.addColorStop(1, "#070a11");
      pen.fillStyle = glow;
      pen.fillRect(0, 0, width, height);
    }
    pen.drawImage(picture, 0, 0);
    const unit = copy.width / this.view.clientWidth;
    pen.font = `600 ${17 * unit}px "Segoe UI", system-ui, sans-serif`;
    pen.fillStyle = "#e8edf5";
    pen.fillText(this.head.textContent, 18 * unit, 32 * unit);
    const chosen = chosenElement(this.state);
    if (chosen && chosen.level !== "ok") {
      const text = `! ${LEVEL_TITLES[chosen.level](chosen.name.toLowerCase())}`;
      const wide = pen.measureText(text).width + 24 * unit;
      pen.fillStyle = chosen.level === "unreliable" ? "#c62f2f" : "#a86f00";
      pen.fillRect(18 * unit, 44 * unit, wide, 30 * unit);
      pen.fillStyle = "#ffffff";
      pen.fillText(text, 30 * unit, 65 * unit);
    }
    return copy;
  }
}
