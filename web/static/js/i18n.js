export const boot = JSON.parse(document.getElementById("boot").textContent);
const LANGUAGES = ["en", ...Object.keys(boot.translations)];

const KEY = "orbital-lab-language";
const SKIPPED = "script, style, pre, code, .katex";
const NAMES = ["aria-label", "title", "alt"];

function chosenLanguage() {
  let saved = null;
  try {
    saved = localStorage.getItem(KEY);
  } catch {
    saved = null;
  }
  if (LANGUAGES.includes(saved)) return saved;
  const wanted = navigator.languages.map((name) => name.slice(0, 2)).find((name) => LANGUAGES.includes(name));
  return wanted ?? "en";
}

export const language = chosenLanguage();
const { phrases, patterns } = language === "en" ? { phrases: {}, patterns: [] } : boot.translations[language];
const rules = patterns.map(([from, to]) => [new RegExp(`^${from}$`), to]);

export function t(text, values = {}) {
  return (phrases[text] ?? text).replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);
}

export const tn = (count, one, many, values = {}) => t(count === 1 ? one : many, { n: count, ...values });

export function fromServer(text) {
  if (phrases[text]) return phrases[text];
  const rule = rules.find(([from]) => from.test(text));
  return rule ? text.replace(...rule) : text;
}

export function translatePage() {
  document.documentElement.lang = language;
  document.title = t(document.title);
  if (language === "en") return;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    if (node.parentElement.closest(SKIPPED)) continue;
    const text = node.data.trim().replace(/\s+/g, " ");
    if (phrases[text]) node.data = node.data.replace(/^(\s*)[\s\S]*?(\s*)$/, (_, before, after) => before + phrases[text] + after);
  }
  for (const name of NAMES) {
    for (const node of document.querySelectorAll(`[${name}]`)) node.setAttribute(name, t(node.getAttribute(name)));
  }
}

export function setLanguage(name) {
  try {
    localStorage.setItem(KEY, name);
  } catch {
    return;
  }
  location.reload();
}
