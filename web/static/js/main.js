import { getJson } from "./api.js";
import { AgentFeed } from "./agent.js";
import { Controls } from "./controls.js";
import { comparison, explain } from "./explain.js";
import { prepareExport } from "./export.js";
import { element, scientific } from "./format.js";
import { fromServer, language, setLanguage, t, translatePage } from "./i18n.js";
import { Lessons } from "./lessons.js";
import { isWholeAtom, Pane, viewTitle } from "./pane.js";
import { calm } from "./scene.js";
import { prepareShare } from "./share.js";
import { applyLink, hashOf, readHash, tidy } from "./state.js";

const byId = (id) => document.getElementById(id);
translatePage();
const phone = window.matchMedia("(max-width: 860px)");
const app = { ...readHash(location.hash), active: 0, learning: false };
if (calm && !/(^|[#&])spin=/.test(location.hash)) app.states[0].view.spin = false;
const panes = [];
const timers = [0, 0];

const current = () => app.states[app.active];
const shownPanes = () => panes.slice(0, app.compare ? 2 : 1);

function addPane() {
  const pane = new Pane(byId("viewports"), byId("plots"), {
    onActivate: (chosen) => activate(panes.indexOf(chosen)),
    onPick: (chosen, { degree, order }) => {
      activate(panes.indexOf(chosen));
      edit(({ harmonics: h }) => Object.assign(h, { terms: [{ l: degree, m: order, a: 1, p: 0 }], active: 0, view: "single" }));
    },
    onChange: loaded,
  });
  panes.push(pane);
  const [first, second] = panes;
  if (!second) return;
  first.stage.onMove = () => second.stage.follow(first.stage);
  second.stage.onMove = () => first.stage.follow(second.stage);
  second.stage.onRest = (until) => (first.stage.restUntil = until);
  second.stage.driven = true;
}

function activate(index) {
  if (!app.compare || index === app.active) return;
  app.active = index;
  sync();
  describe();
}

function sync() {
  app.states.forEach(tidy);
  const state = current();
  document.body.dataset.mode = state.mode;
  document.body.dataset.compare = app.compare;
  for (const button of document.querySelectorAll(".modes button")) {
    button.setAttribute("aria-pressed", button.dataset.mode === state.mode);
  }
  byId("compare").setAttribute("aria-pressed", app.compare);
  for (const button of document.querySelectorAll("#sides button")) {
    button.setAttribute("aria-pressed", Number(button.dataset.side) === app.active);
  }
  panes.forEach((pane, index) => {
    const visible = index === 0 || app.compare;
    pane.box.hidden = pane.plots.hidden = !visible;
    pane.box.classList.toggle("active", app.compare && index === app.active);
  });
  byId("same-scale").checked = app.sameScale;
  controls.sync();
  history.replaceState(null, "", `#${hashOf(app.states, app.compare, app.sameScale)}`);
}

function load(index) {
  clearTimeout(timers[index]);
  document.body.dataset.busy = "true";
  return panes[index].load(app.states[index]);
}

function edit(change) {
  change(current());
  controls.markExample(null);
  sync();
  const index = app.active;
  document.body.dataset.busy = "true";
  clearTimeout(timers[index]);
  timers[index] = setTimeout(() => load(index), 30);
}

function relook(change) {
  change(current());
  sync();
  for (const pane of shownPanes()) pane.present(app.states[panes.indexOf(pane)]);
  describe();
}

function loaded() {
  matchScales();
  describe();
  if (shownPanes().every((pane) => pane.box.dataset.busy === "false")) document.body.dataset.busy = "false";
}

function matchScales() {
  const visible = shownPanes();
  const extents = visible.map((pane) => pane.extent);
  const warped = visible.map((pane) => pane.state && isWholeAtom(pane.state) && pane.state.atoms.stretch);
  const comparable = app.compare && extents.every(Boolean) && warped[0] === warped[1];
  byId("same-scale").disabled = !comparable;
  const shared = comparable && app.sameScale ? Math.max(...extents) : null;
  for (const pane of visible) pane.setExtent(shared);
}

function describe() {
  const pane = panes[app.active];
  if (!pane.state) return;
  explain(byId("explanation"), pane, (label, visible) => {
    if (visible) pane.hidden.delete(label);
    else pane.hidden.add(label);
    pane.present(pane.state);
    describe();
  });
  byId("versus").hidden = !app.compare;
  if (app.compare) comparison(byId("versus-table"), panes);
}

function setCompare(on) {
  if (on && !app.compare) {
    const link = hashOf([app.states[0]], false, true);
    applyLink(app.states[1], link);
  }
  if (!on) {
    if (app.active === 1) applyLink(app.states[0], hashOf([app.states[1]], false, true));
    app.active = 0;
  }
  app.compare = on;
  if (on && panes.length < 2) addPane();
  if (on) app.active = 1;
}

function openAll(link) {
  const saved = readHash(link);
  const look = app.states[0].view;
  app.states.forEach((state, index) => {
    Object.assign(state, saved.states[index]);
    state.view = look;
  });
  app.compare = saved.compare;
  app.active = 0;
  app.sameScale = saved.sameScale;
  for (const pane of panes) pane.hidden.clear();
  if (app.compare && panes.length < 2) addPane();
  controls.markExample(link);
  sync();
  return Promise.all(shownPanes().map((_, index) => load(index)));
}

function openInActive(link) {
  panes[app.active].hidden.clear();
  applyLink(current(), link);
  controls.markExample(link);
  sync();
  return load(app.active);
}

function showTab(name) {
  document.body.dataset.tab = name;
  for (const button of document.querySelectorAll("#tabs button")) button.setAttribute("aria-selected", button.dataset.tab === name);
}

function setLearning(on, step = 0) {
  app.learning = on;
  document.body.dataset.learning = on;
  byId("learn").setAttribute("aria-pressed", on);
  if (!on) return;
  showTab("explain");
  lessons.start(step);
}

const controls = new Controls({
  getState: current,
  edit,
  relook,
  openLink: (link) => openInActive(link),
  chooseElement: (z) => {
    panes[app.active].hidden.clear();
    edit(({ atoms }) => (atoms.z = z));
  },
});
const lessons = new Lessons(byId("lesson"), {
  open: openAll,
  close: () => setLearning(false),
  replay: () => panes[0].stage.startReplay(),
});

document.querySelector(".modes").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) edit((state) => (state.mode = button.dataset.mode));
});
byId("compare").addEventListener("click", () => {
  setCompare(!app.compare);
  sync();
  shownPanes().forEach((_, index) => load(index));
});
byId("sides").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) activate(Number(button.dataset.side));
});
byId("same-scale").addEventListener("change", (event) => {
  app.sameScale = event.target.checked;
  sync();
  matchScales();
});
byId("language").value = language;
byId("language").addEventListener("change", (event) => setLanguage(event.target.value));
byId("learn").addEventListener("click", () => setLearning(!app.learning));
byId("tabs").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) showTab(button.dataset.tab);
});
for (const button of document.querySelectorAll(".replay")) {
  button.addEventListener("click", () => panes[app.active].stage.startReplay());
}
byId("reset-view").addEventListener("click", () => shownPanes().forEach(({ stage }) => stage.resetCamera()));
for (const button of document.querySelectorAll("dialog .close")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}
for (const dialog of document.querySelectorAll("dialog")) {
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}
byId("accuracy").addEventListener("click", async () => {
  byId("accuracy-dialog").showModal();
  const body = byId("checks").querySelector("tbody");
  const message = (text) => {
    const cell = element("td", text);
    cell.colSpan = 5;
    const row = element("tr");
    row.append(cell);
    body.replaceChildren(row);
  };
  message(t("Computing"));
  try {
    const checks = await getJson("api/validation");
    body.replaceChildren(
      ...checks.map(({ group, name, error, limit, passes }) => {
        const row = element("tr");
        const result = passes ? t("Pass") : t("Fail");
        const cells = [t(group), fromServer(name), scientific(error), scientific(limit), result];
        row.append(...cells.map((text) => element("td", text)));
        return row;
      }),
    );
  } catch (error) {
    message(error.message);
  }
});
prepareShare(() => hashOf(app.states, app.compare, app.sameScale));
prepareExport(() => ({ pane: panes[app.active], state: current() }));
new AgentFeed((link) => {
  if (app.learning) setLearning(false);
  return openInActive(link);
}, () => viewTitle(current()).textContent);

window.addEventListener("hashchange", () => {
  const saved = readHash(location.hash);
  app.states = saved.states;
  app.compare = saved.compare;
  app.sameScale = saved.sameScale;
  app.active = 0;
  if (app.compare && panes.length < 2) addPane();
  for (const pane of panes) pane.hidden.clear();
  sync();
  shownPanes().forEach((_, index) => load(index));
});

addPane();
if (app.compare) addPane();
showTab(phone.matches ? "explain" : "controls");
sync();
shownPanes().forEach((_, index) => load(index));
