import { palettes } from "./boot.js";

export const NEUTRAL = "#8d97a8";
const SHELLS = ["#338ced", "#e76624", "#00a888", "#d28e05", "#e24d8b", "#0aac23", "#9887ef"];

export const seriesColour = (index) => SHELLS[index];
export const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
export const phaseColour = (angle) => [0, -2.0944, 2.0944].map((shift) => 0.56 + 0.4 * Math.cos(angle + shift));
export const css = (channels) => `rgb(${channels.map((v) => Math.round(255 * v)).join(" ")})`;

export function phaseRamp() {
  const stops = Array.from({ length: 13 }, (_, i) => css(phaseColour((2 * Math.PI * i) / 12)));
  return `linear-gradient(90deg, ${stops.join(", ")})`;
}

export function fieldColour(mode, palette, re, im) {
  if (mode === "phase") return phaseColour(Math.atan2(im, re));
  const target = rgb(palettes[palette][re >= 0 ? 0 : 1]);
  if (mode === "sign") return target;
  const neutral = rgb(NEUTRAL);
  const amount = Math.min(1, Math.abs(re));
  return target.map((v, i) => neutral[i] + (v - neutral[i]) * amount);
}
