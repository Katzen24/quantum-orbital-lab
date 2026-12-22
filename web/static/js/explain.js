import { limits } from "./boot.js";
import { seriesColour } from "./colours.js";
import { groupIndex } from "./data.js";
import { configuration, element, energy, facts, length, maths, rich, signed } from "./format.js";
import { harmonicTex, radialTex } from "./formulas.js";
import { t, tn } from "./i18n.js";
import { chosenElement, isWholeAtom, viewTitle } from "./pane.js";
import { targetSubshell } from "./state.js";

const LETTERS = "spdfghiklmno";
const LIKE = {
  s: t("An s orbital is a ball: the same in every direction."),
  p: t("A p orbital looks like a dumbbell: two lobes on opposite sides."),
  d: t("A d orbital has four lobes, or two lobes and a ring."),
  f: t("An f orbital has six or eight lobes, or two lobes and two rings."),
};
const RELIABILITY = { ok: t("Good"), caution: t("With caution"), unreliable: t("Poor") };
const LONGEST_FORMULA = 7;

const section = (title, ...content) => {
  const box = element("section");
  box.append(element("h3", title), ...content);
  return box;
};

const formula = (tex) => maths(tex, true);

export const zeroLines = (l, m) => {
  const upright = Math.abs(m);
  return { upright, around: l - upright };
};

function harmonicStory({ l, m }, h) {
  const { upright, around } = zeroLines(l, m);
  const parts = [];
  if (l === 0) parts.push(t("This is the simplest wave a sphere can have. It has the same strength in every direction, so the shape is a ball."));
  else {
    parts.push(
      tn(l, "Think of a wave wrapped around a ball. This one is zero along 1 line.", "Think of a wave wrapped around a ball. This one is zero along {n} lines."),
    );
    parts.push(
      t("Lines through both poles, like meridians on a globe: {upright}. Lines around, like parallels: {around}.", { upright, around }),
    );
    parts.push(t("Crossing one of those lines changes the sign, and with it the colour. A larger $l$ means more lines and finer detail."));
  }
  if (h.basis === "complex" && m && (h.part === "magnitude" || h.part === "density")) {
    parts.push(
      tn(
        Math.abs(m),
        "In complex form the size does not depend on $\\varphi$, so the shape is round about the axis. The phase turns once per lap, which is what the colours show.",
        "In complex form the size does not depend on $\\varphi$, so the shape is round about the axis. The phase turns {n} times per lap, which is what the colours show.",
      ),
    );
  }
  if (h.shape === "lobes") parts.push(t("The lobes are not an object in space. They are a chart: distance from the centre means strength."));
  return parts;
}

function harmonicPanel(state, { picture, items }) {
  const h = state.harmonics;
  if (items) {
    return [
      rich(t("Each row is one $l$ and each column one $m$, from $-l$ to $l$. A row has $2l+1$ shapes, and any wave on a sphere is a sum of shapes like these.")),
      formula("f(\\theta,\\varphi)=\\sum_{l=0}^{\\infty}\\sum_{m=-l}^{l} c_{lm}\\,Y_{lm}(\\theta,\\varphi)"),
      rich(t("It is the same idea as splitting a sound into notes, but on a ball instead of a string.")),
    ];
  }
  const { meta } = picture;
  const only = h.terms.length === 1 ? h.terms[0] : null;
  const checks = section(
    t("Checked by the engine"),
    facts([
      [t("Largest value"), meta.peak.toFixed(4), t("on the drawn mesh")],
      [t("Total ∫|f|² dΩ"), meta.integrated_square.toFixed(6), t("expected {value}", { value: meta.squared_norm.toFixed(6) })],
    ]),
  );
  if (!only) {
    const sum = h.terms
      .slice(0, 4)
      .map(({ l, m, a, p }, i) => {
        const turn = h.basis === "complex" && p ? `e^{i\\,${p}^\\circ}\\,` : "";
        return `${a < 0 ? "-" : i ? "+" : ""}${Math.abs(Number(a.toFixed(3)))}\\,${turn}Y_{${l},${m}}`;
      })
      .join("");
    return [
      rich(t("This shape is {n} harmonics added together. Where they agree in sign they grow, and where they disagree they cancel.", { n: h.terms.length })),
      formula(`f = ${sum}${h.terms.length > 4 ? "+\\dots" : ""}`),
      rich(t("Chemists use the same trick to build hybrid orbitals, and any shape on a sphere can be made this way.")),
      checks,
    ];
  }
  const { l, m } = only;
  const name = `Y_{${l},${m}}(\\theta,\\varphi)`;
  const upper = `${Math.abs(m)}`;
  const turn = m === 0 ? "" : h.basis === "complex" ? `\\,e^{${m === 1 ? "" : m === -1 ? "-" : m}i\\varphi}` : `\\,\\${m > 0 ? "cos" : "sin"} ${upper}\\varphi`;
  const general = `${name} = N\\,P_{${l}}^{${h.basis === "complex" ? m : upper}}(\\cos\\theta)${turn}`;
  const { upright, around } = zeroLines(l, m);
  return [
    ...harmonicStory(only, h).map((text) => rich(text)),
    section(
      t("The formula"),
      formula(l > LONGEST_FORMULA ? general : `${name} = ${harmonicTex(l, m, h.basis)}`),
      rich(t("$\\theta$ is the angle down from the north pole and $\\varphi$ is the longitude."), "p", "hint"),
    ),
    section(
      t("In numbers"),
      facts([
        [t("Lines through the poles"), `${upright}`, "|m|"],
        [t("Lines around"), `${around}`, "l − |m|"],
        [t("Angular momentum"), `${Math.sqrt(l * (l + 1)).toFixed(3)} ħ`, "√(l(l + 1))"],
        [t("Through the centre"), l % 2 ? t("Flips sign") : t("Same sign"), l % 2 ? t("odd parity") : t("even parity")],
      ]),
    ),
    checks,
  ];
}

function hydrogenPanel(state, { picture, info }) {
  const { n, l, m, z, basis } = state.hydrogen;
  const letter = LETTERS[l];
  const parts = [
    t(
      "An electron is not a small planet going around the nucleus. What physics gives is the chance of finding it at each place, and this cloud is that chance for the {state} state.",
      { state: `${n}${letter}` },
    ),
  ];
  if (LIKE[letter]) parts.push(LIKE[letter]);
  if (info.radial_nodes) {
    parts.push(
      tn(
        info.radial_nodes,
        "There is 1 empty sphere inside it, where the electron is never found. The curve below touches zero there. Use “Cut it open” to see it.",
        "There are {n} empty spheres inside it, where the electron is never found. The curve below touches zero there. Use “Cut it open” to see them.",
      ),
    );
  } else parts.push(t("The curve below has a single peak: there is no empty sphere inside this cloud."));
  if (z > 1) parts.push(t("With {z} protons in the nucleus the cloud is {z} times smaller than in hydrogen.", { z }));
  const sampled = picture.meta.sampled_mean_radius;
  const radius = `\\rho=\\frac{${z === 1 ? "2" : 2 * z}r}{${n === 1 ? "" : n}a_0}`;
  return [
    ...parts.map((text) => rich(text)),
    section(
      t("The formula"),
      formula(`\\psi_{${n},${l},${m}} = R_{${n}${n > 9 ? "," : ""}${l}}(r)\\;Y_{${l},${m}}(\\theta,\\varphi)`),
      formula(n > LONGEST_FORMULA ? `R = C\\,\\rho^{${l}}L_{${n - l - 1}}^{${2 * l + 1}}(\\rho)\\,e^{-\\rho/2}` : radialTex(n, l)),
      formula(radius),
      formula(`E_{${n}} = -13.6\\,\\text{eV}\\cdot\\frac{${z === 1 ? "1" : `${z}^2`}}{${n}^2}`),
      rich(t("$|\\psi|^2$ is the chance per unit of volume. $a_0$ is the Bohr radius, 0.0529 nm. $C$ makes the total chance equal to 1."), "p", "hint"),
    ),
    section(
      t("In numbers"),
      facts([
        [t("Energy"), `${energy(info.energy_ev)} eV`, t("0 means the electron is free")],
        [t("Average distance"), `${length(info.mean_radius)} a₀`, sampled ? t("the dots give {r}", { r: length(sampled) }) : `${length((info.mean_radius * limits.bohrPm) / 1000)} nm`],
        [t("Empty spheres"), `${info.radial_nodes}`, "n − l − 1"],
        [t("Empty planes or cones"), `${info.angular_nodes}`, "l"],
      ]),
      rich(t("{n} states share this energy, which is $2n^2$ counting spin.", { n: info.degeneracy }), "p", "hint"),
    ),
    basis === "complex" && m
      ? rich(t("In complex form the cloud is round about the axis and the wave travels around it. The colours show its phase."))
      : "",
  ];
}

function atomPanel(state, { info }, hidden, onToggle) {
  const a = state.atoms;
  const wholeAtom = isWholeAtom(state);
  const chosen = chosenElement(state);
  const widest = info.subshells.reduce((x, y) => (y.mean_radius > x.mean_radius ? y : x));
  const shells = Math.max(...info.subshells.map((s) => s.n));
  const outer = info.subshells.filter((s) => s.n === shells).reduce((sum, s) => sum + s.electrons, 0);
  const lower = chosen.name.toLowerCase();
  const parts = [];
  if (wholeAtom) {
    parts.push(
      t(
        "A neutral {name} atom. Electrons: {z}. Shells in use: {shells}. In the outermost shell: {outer}. Those outer electrons take the largest part in chemistry.",
        { name: lower, z: a.z, shells, outer },
      )
    );
    parts.push(t("The inner shells are small because the full charge of the nucleus pulls them in, and the outer ones are shielded by the electrons underneath."));
  } else {
    const { l } = targetSubshell(a);
    parts.push(t("This is one {orbital} orbital of {name}. It has the same shapes as in hydrogen, but its size depends on all the other electrons.", { orbital: a.target, name: lower }), LIKE["spdf"[l]]);
  }
  if (chosen.level !== "ok") {
    const text =
      chosen.level === "unreliable"
        ? t("Treat this picture as an illustration only. The model leaves out effects that matter in an atom this heavy.")
        : t("The model starts to lose accuracy at this weight, so read the numbers with care.");
    parts.push(text);
  }
  const model =
    a.model === "scf"
      ? [
          formula("\\Bigl[-\\tfrac12\\nabla^2 + V[\\rho](r)\\Bigr]\\,\\phi_i = \\varepsilon_i\\,\\phi_i"),
          formula("\\rho(r)=\\sum_i |\\phi_i|^2"),
          rich(t("Every electron moves in the average field $V$ of the nucleus and of all the others. But that field depends on where the electrons are, so the engine repeats the calculation until both agree.")),
          rich(t("For {name} it took {n} rounds.", { name: lower, n: info.iterations }), "p", "hint"),
        ]
      : [
          formula("Z_{\\text{eff}} = Z - S"),
          rich(t("Slater's rules from 1930: each electron feels the nucleus minus a fixed amount $S$ of shielding. It is quick and rough, good for comparing with the full calculation.")),
        ];
  const table = element("table");
  const head = element("tr");
  for (const name of [t("Subshell"), t("Electrons"), t("Energy, eV"), t("Average r, a₀")]) head.append(element("th", name));
  const top = element("thead");
  top.append(head);
  const body = element("tbody");
  for (const subshell of info.subshells) {
    const label = element("label");
    const box = element("input");
    box.type = "checkbox";
    box.checked = !hidden.has(subshell.label);
    box.disabled = !wholeAtom;
    box.addEventListener("change", () => onToggle(subshell.label, box.checked));
    const swatch = element("span", undefined, "swatch");
    swatch.style.background = seriesColour(groupIndex(subshell, a.colour));
    label.append(box, swatch, subshell.label);
    const first = element("td");
    first.append(label);
    const row = element("tr");
    row.append(
      first,
      element("td", t("{n} of {capacity}", { n: subshell.electrons, capacity: subshell.capacity })),
      element("td", energy(subshell.energy_ev)),
      element("td", length(subshell.mean_radius)),
    );
    body.append(row);
  }
  table.append(top, body);
  return [
    ...parts.map((text) => rich(text)),
    section(a.model === "scf" ? t("The model") : t("The simple model"), ...model),
    section(
      t("In numbers"),
      facts([
        [t("Configuration"), configuration(info.configuration)],
        [t("Total energy"), info.energies ? `${energy(info.energies.total)} Eh` : t("Not defined"), info.energies ? "1 Eh = 27.2 eV" : t("orbitals only")],
        [t("Widest subshell"), widest.label, t("average {r} a₀", { r: length(widest.mean_radius) })],
        [t("Reliability"), RELIABILITY[chosen.level]],
      ]),
    ),
    section(wholeAtom ? t("Subshells: untick one to hide it") : t("Subshells"), table),
  ];
}

export function explain(host, pane, onToggle) {
  const { state, result } = pane;
  const title = element("h2");
  title.append(viewTitle(state));
  host.replaceChildren(title);
  if (!result) return;
  const panels = { harmonics: harmonicPanel, hydrogen: hydrogenPanel, atoms: atomPanel };
  host.append(...panels[state.mode](state, result, pane.hidden, onToggle).filter(Boolean));
}

function summary({ state, result }) {
  if (!result) return {};
  if (state.mode === "harmonics") {
    const h = state.harmonics;
    if (result.items) return { [t("Shapes")]: `${result.items.length}` };
    const rows = { [t("Largest value")]: result.picture.meta.peak.toFixed(4) };
    if (h.terms.length === 1) {
      const { l, m } = h.terms[0];
      const { upright, around } = zeroLines(l, m);
      Object.assign(rows, { "l, m": `${l}, ${signed(m)}`, [t("Lines through the poles")]: `${upright}`, [t("Lines around")]: `${around}` });
      rows[t("Angular momentum")] = `${Math.sqrt(l * (l + 1)).toFixed(3)} ħ`;
    }
    return rows;
  }
  if (state.mode === "hydrogen") {
    const { info } = result;
    return {
      [t("Energy, eV")]: energy(info.energy_ev),
      [t("Average distance, a₀")]: length(info.mean_radius),
      [t("Empty spheres")]: `${info.radial_nodes}`,
      [t("Empty planes or cones")]: `${info.angular_nodes}`,
    };
  }
  const { info } = result;
  const widest = Math.max(...info.subshells.map((s) => s.mean_radius));
  return {
    [t("Electrons")]: `${state.atoms.z}`,
    [t("Configuration")]: configuration(info.configuration),
    [t("Total energy, Eh")]: info.energies ? energy(info.energies.total) : t("Not defined"),
    [t("Average distance of the widest subshell, a₀")]: length(widest),
    [t("1s orbital energy, eV")]: energy(info.subshells[0].energy_ev),
    [t("Reliability")]: RELIABILITY[chosenElement(state).level],
  };
}

export function comparison(host, panes) {
  const sides = panes.map(summary);
  const table = element("table", undefined, "versus");
  const head = element("tr");
  head.append(element("th", ""));
  for (const pane of panes) {
    const cell = element("th");
    if (pane.state) cell.append(viewTitle(pane.state));
    head.append(cell);
  }
  const top = element("thead");
  top.append(head);
  const body = element("tbody");
  for (const name of new Set(sides.flatMap(Object.keys))) {
    const row = element("tr");
    row.append(element("td", name), ...sides.map((side) => element("td", side[name] ?? "")));
    body.append(row);
  }
  table.append(top, body);
  host.replaceChildren(table);
}
