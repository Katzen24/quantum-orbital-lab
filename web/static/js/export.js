import { t } from "./i18n.js";
import { isWholeAtom, viewTitle } from "./pane.js";
import { viewParams } from "./state.js";

const byId = (id) => document.getElementById(id);

function download(blob, name) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

const fileName = (state) =>
  viewTitle(state)
    .textContent.toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/−/g, "neg")
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-|-$/g, "");

export function prepareExport(getView) {
  const dialog = byId("export-dialog");
  const problem = byId("export-problem");
  byId("export").addEventListener("click", () => {
    const { state } = getView();
    const table = state.mode === "harmonics" && state.harmonics.view === "table";
    const none = isWholeAtom(state) || table;
    byId("no-model").hidden = !none;
    byId("no-model").textContent = table
      ? t("Open one shape to get its 3D model.")
      : t("A whole atom is a cloud with no surface, so it has no 3D model. Choose one orbital under Show to get one.");
    for (const button of dialog.querySelectorAll("[data-model]")) button.disabled = none;
    byId("print-size").disabled = none;
    problem.textContent = "";
    dialog.showModal();
  });
  for (const button of dialog.querySelectorAll("[data-image]")) {
    button.addEventListener("click", () => {
      const { pane, state } = getView();
      const picture = pane.image({ transparent: button.dataset.image === "transparent" });
      picture.toBlob((blob) => download(blob, `${fileName(state)}.png`));
    });
  }
  for (const button of dialog.querySelectorAll("[data-model]")) {
    button.addEventListener("click", async () => {
      const { state } = getView();
      const kind = button.dataset.model;
      const query = new URLSearchParams({ ...viewParams(state), millimetres: byId("print-size").value || 80 });
      button.disabled = true;
      problem.textContent = "";
      try {
        const response = await fetch(`api/model.${kind}?${query}`);
        if (!response.ok) throw new Error((await response.json()).error);
        download(await response.blob(), `${fileName(state)}.${kind}`);
      } catch (error) {
        problem.textContent = error.message;
      }
      button.disabled = false;
    });
  }
}
