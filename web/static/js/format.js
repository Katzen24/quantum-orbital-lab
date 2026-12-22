const SUPERSCRIPTS = "⁰¹²³⁴⁵⁶⁷⁸⁹";

export const signed = (value) => (value < 0 ? `−${-value}` : `${value}`);
export const superscript = (value) => String(value).replace(/\d/g, (digit) => SUPERSCRIPTS[digit]);
export const configuration = (text) => text.replace(/([spdf])(\d+)/g, (_, type, count) => type + superscript(count));

export function energy(value) {
  const size = Math.abs(value);
  const digits = size >= 1000 ? 0 : size >= 100 ? 1 : size >= 1 ? 2 : 3;
  return value.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits }).replace("-", "−");
}

export const length = (value) => (value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toPrecision(3));
export const scientific = (value) => (value === 0 ? "0" : value.toExponential(1).replace("-", "−"));

export function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

export function symbol(base, lower, upper) {
  const node = element("span", undefined, "maths");
  node.append(base);
  if (lower !== undefined) node.append(element("sub", lower));
  if (upper !== undefined) node.append(element("sup", upper));
  return node;
}

export function facts(entries) {
  const list = element("dl", undefined, "facts");
  for (const [name, value, note] of entries) {
    const box = element("div");
    const detail = element("dd", value);
    if (note) detail.append(element("small", note));
    box.append(element("dt", name), detail);
    list.append(box);
  }
  return list;
}

const REAL_NAMES = {
  "0,0": "s",
  "1,0": "pz",
  "1,1": "px",
  "1,-1": "py",
  "2,0": "dz²",
  "2,1": "dxz",
  "2,-1": "dyz",
  "2,2": "dx²−y²",
  "2,-2": "dxy",
};

export function orbitalName(n, l, m, basis) {
  const letter = "spdfghiklmno"[l];
  const known = basis === "real" ? REAL_NAMES[`${l},${m}`] : undefined;
  const node = element("span", String(n));
  if (known) {
    node.append(known[0]);
    if (known.length > 1) node.append(element("sub", known.slice(1)));
  } else {
    node.append(`${letter}, m = ${signed(m)}`);
  }
  return node;
}

export function maths(tex, display = false) {
  const node = element(display ? "div" : "span", undefined, display ? "formula" : "tex");
  window.katex.render(tex, node, { displayMode: display, throwOnError: false });
  return node;
}

export function rich(text, tag = "p", className) {
  const node = element(tag, undefined, className);
  text.split("$").forEach((part, index) => {
    if (part) node.append(index % 2 ? maths(part) : part);
  });
  return node;
}
