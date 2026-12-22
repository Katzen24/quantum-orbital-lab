import { boot, fromServer, t } from "./i18n.js";

export { boot };
export const { limits, palettes, choices, defaults } = boot;
export const elements = boot.elements.map((element) => ({
  ...element,
  name: t(element.name),
  reasons: element.reasons.map(fromServer),
}));
export const examples = boot.examples.map((example) => ({ ...example, title: t(example.title), note: t(example.note) }));
