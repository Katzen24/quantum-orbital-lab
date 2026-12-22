import { elements } from "./boot.js";
import { element } from "./format.js";
import { t } from "./i18n.js";

const ROWS = [
  [1, 2, 1],
  [3, 10, 2],
  [11, 18, 3],
  [19, 36, 4],
  [37, 54, 5],
  [55, 86, 6],
  [87, 118, 7],
];
const MEANING = { ok: t("reliable"), caution: t("with caution"), unreliable: t("probably wrong") };

function place(z) {
  if (z >= 57 && z <= 71) return [9, z - 57 + 3];
  if (z >= 89 && z <= 103) return [10, z - 89 + 3];
  const [first, last, row] = ROWS.find(([low, high]) => z >= low && z <= high);
  const fromStart = z - first + 1;
  return fromStart <= (row === 1 ? 1 : 2) ? [row, fromStart] : [row, 18 - (last - z)];
}

export class ElementTable {
  constructor(host, onChoose, { small = false } = {}) {
    this.host = host;
    host.classList.add("table-of-elements");
    host.append(
      ...elements.map(({ atomic_number: z, symbol, name, level }) => {
        const cell = element("button", undefined, level);
        cell.type = "button";
        cell.dataset.z = z;
        cell.title = `${name}, Z = ${z}: ${MEANING[level]}`;
        cell.setAttribute("aria-label", cell.title);
        cell.style.gridArea = place(z).join(" / ");
        if (small) cell.tabIndex = -1;
        else cell.append(element("small", z), symbol);
        cell.addEventListener("click", () => onChoose(z));
        return cell;
      }),
    );
  }

  mark(z) {
    for (const cell of this.host.children) cell.setAttribute("aria-pressed", Number(cell.dataset.z) === z);
  }
}
