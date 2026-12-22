import { elements, examples, limits } from "./boot.js";
import { colourMode, needsPhase } from "./data.js";
import { zeroLines } from "./explain.js";
import { element, length, signed, symbol } from "./format.js";
import { t, tn } from "./i18n.js";
import { subshellsOf, targetSubshell } from "./state.js";
import { ElementTable } from "./table.js";

const byId = (id) => document.getElementById(id);
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const LOOK_ONLY = new Set(["cut", "colour", "palette", "axes", "spin", "oscillate", "wireframe"]);

function pairSlider(id, onChange) {
  const box = byId(id);
  const range = byId(`${id}-range`);
  const send = (source) => {
    if (source.value === "" || !Number.isFinite(source.valueAsNumber)) return;
    onChange(clamp(source.valueAsNumber, Number(box.min), Number(box.max)));
  };
  range.addEventListener("input", () => send(range));
  box.addEventListener("input", () => send(box));
  box.addEventListener("change", () => {
    box.value = range.dataset.current;
  });
  return (value, low, high, rangeHigh = high) => {
    if (low !== undefined) {
      box.min = range.min = low;
      box.max = high;
      range.max = Math.max(rangeHigh, value);
      range.disabled = low === high;
    }
    range.value = value;
    range.dataset.current = value;
    if (document.activeElement !== box || box.valueAsNumber !== value) box.value = value;
  };
}

export class Controls {
  constructor({ getState, edit, relook, openLink, chooseElement }) {
    Object.assign(this, { getState, edit, relook });
    const slide = (id, change) => pairSlider(id, (value) => edit((state) => change(state, value)));
    const term = (state) => state.harmonics.terms[state.harmonics.active];
    this.sliders = {
      l: slide("h-l", (s, v) => (term(s).l = v)),
      m: slide("h-m", (s, v) => (term(s).m = v)),
      rows: slide("h-rows", (s, v) => (s.harmonics.rows = v)),
      relief: slide("h-relief", (s, v) => (s.harmonics.relief = v)),
      n: slide("y-n", (s, v) => (s.hydrogen.n = v)),
      hl: slide("y-l", (s, v) => (s.hydrogen.l = v)),
      hm: slide("y-m", (s, v) => (s.hydrogen.m = v)),
      z: slide("y-z", (s, v) => (s.hydrogen.z = v)),
      probability: slide("y-p", (s, v) => (s.hydrogen.probability = v)),
      am: slide("a-m", (s, v) => (s.atoms.m = v)),
    };
    this.bind();
    this.fillExamples(openLink);
    this.mini = new ElementTable(byId("mini-table"), chooseElement, { small: true });
    this.large = new ElementTable(byId("periodic"), (z) => {
      byId("table-dialog").close();
      chooseElement(z);
    });
    byId("add-term").addEventListener("click", () =>
      edit(({ harmonics: h }) => {
        const { l, m } = h.terms[h.active];
        h.terms.push({ l: Math.min(l + 1, limits.surfaceDegree), m, a: 1, p: 0 });
        h.active = h.terms.length - 1;
      }),
    );
    byId("atom-target").addEventListener("change", (event) =>
      edit(({ atoms: a }) => {
        a.target = event.target.value;
        a.m = 0;
        a.cut = event.target.value === "whole";
      }),
    );
    byId("previous-element").addEventListener("click", () => chooseElement(getState().atoms.z - 1));
    byId("next-element").addEventListener("click", () => chooseElement(getState().atoms.z + 1));
    byId("open-table").addEventListener("click", () => byId("table-dialog").showModal());
    byId("large-table").addEventListener("click", () => byId("table-dialog").showModal());
  }

  bind() {
    this.bound = [...document.querySelectorAll("[data-bind]")].map((node) => {
      const [group, key] = node.dataset.bind.split(".");
      const set = (value) => {
        if (LOOK_ONLY.has(key)) this.relook((state) => (state[group][key] = value));
        else this.edit((state) => (state[group][key] = value));
      };
      if (node.matches(".segmented")) {
        node.addEventListener("click", (event) => {
          const button = event.target.closest("button");
          if (button) set(button.dataset.value);
        });
      } else if (node.type === "checkbox") node.addEventListener("change", () => set(node.checked));
      else node.addEventListener("change", () => set(node.dataset.type === "number" ? Number(node.value) : node.value));
      return { node, group, key };
    });
  }

  fillExamples(openLink) {
    for (const { id, title, note, link } of examples) {
      const button = element("button", undefined, "example");
      button.type = "button";
      button.title = note;
      button.dataset.link = link;
      const picture = element("img");
      picture.src = `api/examples/${id}.png`;
      picture.alt = "";
      picture.loading = "lazy";
      picture.width = picture.height = 88;
      button.append(picture, element("span", title));
      button.addEventListener("click", () => openLink(link, note));
      const mode = new URLSearchParams(link).get("mode");
      document.querySelector(`.examples[data-mode="${mode}"]`).append(button);
    }
  }

  sync() {
    const state = this.getState();
    for (const { node, group, key } of this.bound) {
      const value = state[group][key];
      if (node.matches(".segmented")) {
        for (const button of node.children) button.setAttribute("aria-pressed", button.dataset.value === value);
      } else if (node.type === "checkbox") node.checked = value;
      else node.value = value;
    }
    for (const node of document.querySelectorAll("[data-when]")) {
      const [path, wanted] = node.dataset.when.split("=");
      const [group, key] = path.split(".");
      const value = key === "whole" ? state.atoms.target === "whole" : state[group][key];
      node.hidden = String(value) !== wanted;
    }
    this.syncHarmonics(state);
    this.syncHydrogen(state.hydrogen);
    this.syncAtoms(state.atoms);
  }

  syncHarmonics(state) {
    const h = state.harmonics;
    const { l, m } = h.terms[h.active];
    this.sliders.l(l, 0, limits.surfaceDegree, 20);
    this.sliders.m(m, -l, l);
    this.sliders.rows(h.rows, 1, 6);
    this.sliders.relief(h.relief, 0.05, 0.9);
    byId("hint-l").textContent = l === 0
        ? t("How detailed the wave is. At 0 it is a plain ball.")
        : tn(l, "How detailed the wave is: 1 zero line in total.", "How detailed the wave is: {n} zero lines in total.");
    byId("hint-m").textContent = l === 0
        ? t("With l = 0 there is only one shape.")
        : t("Through the poles: {upright}. Around: {around}.", zeroLines(l, m));
    const phased = h.basis === "complex" && needsPhase(h);
    byId("part").querySelector('[value="imaginary"]').disabled = h.basis === "real";
    byId("part").querySelector('[value="real"]').textContent = h.basis === "real" ? t("Value") : t("Real part");
    byId("colour").disabled = phased;
    byId("colour").querySelector('[value="phase"]').hidden = !phased;
    byId("colour").value = state.mode === "harmonics" ? colourMode(state) : h.colour;
    this.syncTerms(h);
  }

  syncTerms(h) {
    const list = byId("terms");
    byId("add-term").disabled = h.terms.length >= limits.terms;
    if (list.contains(document.activeElement) && document.activeElement.matches("input")) return;
    list.hidden = h.terms.length === 1 && h.basis === "real";
    list.replaceChildren(...h.terms.map((term, index) => this.termRow(h, term, index)));
  }

  termRow(h, term, index) {
    const row = element("li");
    row.classList.toggle("active", index === h.active);
    const pick = element("button");
    pick.type = "button";
    pick.append(symbol("Y", term.l, signed(term.m)));
    pick.setAttribute("aria-label", t("Edit harmonic l {l}, m {m}", term));
    pick.addEventListener("click", () => {
      h.active = index;
      this.sync();
    });
    const box = (key, label) => {
      const input = element("input");
      input.type = "number";
      input.step = key === "a" ? 0.1 : 15;
      input.value = key === "a" ? Number(term.a.toFixed(4)) : term.p;
      input.setAttribute("aria-label", label);
      input.title = label;
      input.addEventListener("input", () => {
        if (Number.isFinite(input.valueAsNumber)) this.edit(() => (term[key] = input.valueAsNumber));
      });
      return input;
    };
    const remove = element("button", "×");
    remove.type = "button";
    remove.disabled = h.terms.length === 1;
    remove.setAttribute("aria-label", t("Remove this harmonic"));
    remove.addEventListener("click", () => this.edit(() => h.terms.splice(index, 1)));
    row.append(pick, box("a", t("Amplitude")), h.basis === "complex" ? box("p", t("Phase in degrees")) : element("span"), remove);
    return row;
  }

  syncHydrogen(y) {
    this.sliders.n(y.n, 1, limits.principal);
    this.sliders.hl(y.l, 0, y.n - 1);
    this.sliders.hm(y.m, -y.l, y.l);
    this.sliders.z(y.z, 1, elements.length, 20);
    this.sliders.probability(y.probability, 10, 95);
    const mean = (3 * y.n ** 2 - y.l * (y.l + 1)) / (2 * y.z);
    byId("hint-n").textContent = t("Energy level and size. The electron is on average {r} a₀ away.", { r: length(mean) });
    const gaps = tn(
      y.l,
      "The shape: 1 flat or conical gap where it is never found.",
      "The shape: {n} flat or conical gaps where it is never found.",
    );
    byId("hint-hl").textContent =
      y.n === 1 ? t("With n = 1 there is only the ball.") : y.l === 0 ? t("The shape: a ball.") : gaps;
    byId("hint-hm").textContent = y.l === 0 ? t("A ball looks the same from every side.") : t("Which way the shape points.");
    byId("hint-z").textContent = y.z === 1 ? t("1 proton: hydrogen.") : t("{name} with all but one electron removed.", { name: elements[y.z - 1].name });
  }

  syncAtoms(a) {
    const chosen = elements[a.z - 1];
    const button = byId("open-table");
    button.className = `element ${chosen.level}`;
    button.querySelector("b").textContent = chosen.symbol;
    button.querySelector("span").textContent = chosen.name;
    button.querySelector("small").textContent = t("Atomic number {z}", { z: a.z });
    byId("previous-element").disabled = a.z === 1;
    byId("next-element").disabled = a.z === elements.length;
    const target = byId("atom-target");
    target.replaceChildren(
      new Option(t("The whole atom"), "whole"),
      ...subshellsOf(a.z).map((label) => new Option(t("One {label} orbital", { label }), label)),
    );
    target.value = a.target;
    if (a.target !== "whole") {
      const { l } = targetSubshell(a);
      this.sliders.am(a.m, -l, l);
    }
    this.mini.mark(a.z);
    this.large.mark(a.z);
  }

  markExample(link) {
    for (const button of document.querySelectorAll(".example")) button.classList.toggle("current", button.dataset.link === link);
  }
}

