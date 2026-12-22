import { choices, defaults, elements, limits } from "./boot.js";

const SUBSHELLS = "spdf";
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const whole = (value, low, high) => clamp(Math.round(value), low, high);

export const encodeTerms = (terms) => terms.map(({ l, m, a, p }) => [l, m, a, p].join(",")).join(";");

export function decodeTerms(text) {
  const terms = text.split(";").map((chunk) => {
    const [l, m, a = 1, p = 0] = chunk.split(",").map(Number);
    return { l, m, a, p };
  });
  return terms.every((term) => Object.values(term).every(Number.isFinite)) ? terms : null;
}

export function freshState() {
  const state = { mode: "harmonics", ...structuredClone(defaults) };
  state.harmonics.terms = decodeTerms(state.harmonics.terms);
  state.harmonics.active = 0;
  return state;
}

export const subshellsOf = (z) => elements[z - 1].configuration.split(" ").map((part) => part.slice(0, 2));
export const targetSubshell = ({ target }) => ({ n: Number(target[0]), l: SUBSHELLS.indexOf(target[1]) });

export function tidy(state) {
  const h = state.harmonics;
  h.terms = h.terms.slice(0, limits.terms);
  for (const term of h.terms) {
    term.l = whole(term.l, 0, limits.surfaceDegree);
    term.m = whole(term.m, -term.l, term.l);
  }
  h.active = clamp(h.active, 0, h.terms.length - 1);
  h.rows = whole(h.rows, 1, 6);
  h.relief = clamp(h.relief, 0.05, 0.9);
  h.detail = whole(h.detail, 16, 512);
  if (h.basis === "real" && h.part === "imaginary") h.part = "real";
  const y = state.hydrogen;
  y.n = whole(y.n, 1, limits.principal);
  y.l = whole(y.l, 0, y.n - 1);
  y.m = whole(y.m, -y.l, y.l);
  y.z = whole(y.z, 1, elements.length);
  y.probability = clamp(y.probability, 10, 95);
  y.points = whole(y.points, 1000, 400000);
  const a = state.atoms;
  a.z = whole(a.z, 1, elements.length);
  a.points = whole(a.points, 1000, 400000);
  if (a.target !== "whole" && !subshellsOf(a.z).includes(a.target)) a.target = "whole";
  const reach = a.target === "whole" ? 0 : targetSubshell(a).l;
  a.m = whole(a.m, -reach, reach);
}

function readGroup(saved, group, allowed, target, usual) {
  for (const [key, fallback] of Object.entries(usual)) {
    const text = saved.get(key);
    if (text === null) continue;
    if (key === "terms") target.terms = decodeTerms(text) ?? target.terms;
    else if (allowed[key]) target[key] = allowed[key].includes(text) ? text : fallback;
    else if (typeof fallback === "boolean") target[key] = text === "true";
    else if (typeof fallback === "number") target[key] = Number.isFinite(Number(text)) ? Number(text) : fallback;
    else target[key] = text;
  }
}

export function applyLink(state, link) {
  const saved = new URLSearchParams(link);
  const usual = freshState();
  const mode = saved.get("mode");
  state.mode = defaults[mode] && mode !== "view" ? mode : "harmonics";
  Object.assign(state[state.mode], usual[state.mode]);
  readGroup(saved, state.mode, choices[state.mode], state[state.mode], defaults[state.mode]);
  readGroup(saved, "view", choices.look, state.view, defaults.view);
  tidy(state);
}

const text = (key, value) => (key === "terms" && typeof value !== "string" ? encodeTerms(value) : String(value));

export function viewParams(state, { look = true } = {}) {
  const saved = { mode: state.mode };
  for (const group of look ? [state.mode, "view"] : [state.mode]) {
    for (const [key, usual] of Object.entries(defaults[group])) {
      const value = text(key, state[group][key]);
      if (value !== text(key, usual)) saved[key] = value;
    }
  }
  return saved;
}

export function readHash(hash) {
  const link = hash.replace(/^#/, "");
  const first = freshState();
  const second = freshState();
  second.view = first.view;
  const own = new URLSearchParams();
  const other = new URLSearchParams();
  for (const [key, value] of new URLSearchParams(link)) {
    if (key.startsWith("b.")) other.set(key.slice(2), value);
    else own.set(key, value);
  }
  applyLink(second, other.toString());
  applyLink(first, own.toString());
  return { states: [first, second], compare: other.has("mode"), sameScale: own.get("scale") !== "own" };
}

export function hashOf(states, compare, sameScale) {
  const saved = new URLSearchParams(viewParams(states[0]));
  if (compare) {
    for (const [key, value] of Object.entries(viewParams(states[1], { look: false }))) saved.set(`b.${key}`, value);
    if (!sameScale) saved.set("scale", "own");
  }
  return saved.toString().replaceAll("%2C", ",").replaceAll("%3B", ";");
}
