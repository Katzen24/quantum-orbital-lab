import { getBuffers, getJson } from "./api.js";
import { t } from "./i18n.js";
import { targetSubshell, viewParams } from "./state.js";

const SHELLS = "KLMNOPQ";
const TYPES = "spdf";

export const groupIndex = (subshell, colour) => (colour === "type" ? subshell.l : subshell.n - 1);
export const groupLabel = (index, colour) =>
  colour === "type" ? t("{type} orbitals", { type: TYPES[index] }) : t("{shell} shell (n = {n})", { shell: SHELLS[index], n: index + 1 });

export const needsPhase = (h) => h.part === "magnitude" || h.part === "density";

export function colourMode(state) {
  if (state.mode === "atoms") return "sign";
  if (state.mode === "hydrogen") return state.hydrogen.basis === "complex" ? "phase" : "sign";
  const h = state.harmonics;
  return h.basis === "complex" && needsPhase(h) ? "phase" : h.colour;
}

const termsText = (terms, basis) => terms.map(({ l, m, a, p }) => [l, m, a, basis === "complex" ? p : 0].join(",")).join(";");

const surfaceQuery = (h, terms, detail) => ({
  terms: termsText(terms, h.basis),
  basis: h.basis,
  part: h.part,
  shape: h.shape,
  relief: h.relief,
  detail,
});

function harmonicTable(h, signal) {
  const wanted = [];
  for (let degree = 0; degree <= h.rows; degree += 1) {
    for (let order = -degree; order <= degree; order += 1) wanted.push({ degree, order });
  }
  return Promise.all(
    wanted.map(async ({ degree, order }) => {
      const drawn = h.part === "imaginary" && order === 0 ? { ...h, part: "real" } : h;
      const query = surfaceQuery(drawn, [{ l: degree, m: order, a: 1, p: 0 }], 48);
      return { degree, order, data: await getBuffers("api/harmonics/surface", query, signal) };
    }),
  );
}

async function loadPicture(state, signal) {
  if (state.mode === "harmonics") {
    const h = state.harmonics;
    if (h.view === "table") return { items: await harmonicTable(h, signal) };
    return { picture: await getBuffers("api/harmonics/surface", surfaceQuery(h, h.terms, h.detail), signal) };
  }
  if (state.mode === "hydrogen") {
    const { n, l, m, z, basis, points, probability } = state.hydrogen;
    const cloud = state.hydrogen.view === "cloud";
    const query = { n, l, m, z, basis, ...(cloud ? { points } : { probability: probability / 100 }) };
    const [picture, info] = await Promise.all([
      getBuffers(`api/hydrogen/${cloud ? "cloud" : "surface"}`, query, signal),
      getJson("api/hydrogen", { n, l, z }, signal),
    ]);
    return { picture, info };
  }
  const { z, model, points, target, filling, m, view } = state.atoms;
  const picture =
    target === "whole"
      ? await getBuffers(`api/atoms/${z}/whole`, { model, points, filling }, signal)
      : await getBuffers(`api/atoms/${z}/${view}`, { model, points, ...targetSubshell(state.atoms), m }, signal);
  const limit = Math.min(80, Math.max(3, picture.meta.extent));
  return { picture, info: await getJson(`api/atoms/${z}`, { model, limit }, signal) };
}

const DRAWN_ONLY = ["cut", "colour", "stretch", "oscillate", "wireframe", "active"];

export function pictureKey(state) {
  const own = { ...state[state.mode] };
  for (const key of DRAWN_ONLY) delete own[key];
  return JSON.stringify([state.mode, own]);
}

export const loadSection = (state, halfWidth, signal) =>
  getBuffers("api/section", { ...viewParams(state), half_width: halfWidth }, signal);

export async function loadView(state, known, signal) {
  const result = known ?? (await loadPicture(state, signal));
  if (result.items) return { ...result, section: null };
  const halfWidth = result.picture.meta.extent;
  return { ...result, halfWidth, section: await loadSection(state, halfWidth, signal) };
}
