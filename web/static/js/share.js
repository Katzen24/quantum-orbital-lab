import { getJson } from "./api.js";
import { boot, t } from "./i18n.js";

const byId = (id) => document.getElementById(id);
const KEY = "orbital-lab-address";
const PATIENCE = 2500;
const IPV4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/;
const isLocal = (address) => /^(localhost|127\.|\[::1\]|0\.0\.0\.0)/.test(new URL(address).hostname);
const isName = (address) => !IPV4.test(new URL(address).hostname);
const withPort = (host) => `http://${host}${location.port ? `:${location.port}` : ""}`;

function savedHost(value) {
  try {
    if (value) localStorage.setItem(KEY, value);
    return localStorage.getItem(KEY);
  } catch {
    return value ?? null;
  }
}

async function isThisProgram(address) {
  try {
    const response = await fetch(`${address}/api/instance`, { signal: AbortSignal.timeout(PATIENCE) });
    return (await response.json()).id === boot.instance;
  } catch {
    return false;
  }
}

async function findAddress() {
  if (!isLocal(location.origin)) return location.origin;
  if (boot.publicUrl && !isLocal(boot.publicUrl)) return boot.publicUrl;
  const { hosts } = await getJson("api/addresses").catch(() => ({ hosts: [] }));
  const saved = savedHost();
  const options = [...new Set([...(saved ? [saved] : []), ...hosts])].map(withPort);
  const answers = await Promise.all(options.map(isThisProgram));
  return options.find((_, index) => answers[index]) ?? null;
}

export async function copyText(text, button) {
  const usual = button.textContent;
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const box = document.createElement("textarea");
    box.value = text;
    box.style.position = "fixed";
    (button.closest("dialog") ?? document.body).append(box);
    box.select();
    document.execCommand("copy");
    box.remove();
  }
  button.textContent = t("Copied");
  setTimeout(() => {
    button.textContent = usual;
  }, 1500);
}

export function prepareShare(currentHash) {
  let base = null;
  const needsAddress = () => isName(base) && base !== location.origin && base !== boot.publicUrl;
  const show = () => {
    byId("share-searching").hidden = true;
    byId("share-ready").hidden = !base;
    byId("share-missing").hidden = Boolean(base);
    byId("share-help").hidden = !base;
    byId("share-address").hidden = Boolean(base) && !needsAddress() && !byId("share-help").open;
    if (!base) return;
    const link = `${base}/#${currentHash()}`;
    byId("share-link").value = link;
    byId("share-code").src = `api/qr.svg?${new URLSearchParams({ text: link })}`;
    byId("share-name-note").hidden = !needsAddress();
  };
  byId("share-help").addEventListener("toggle", () => {
    if (byId("share-searching").hidden) show();
  });
  byId("share").addEventListener("click", async () => {
    byId("share-help").open = false;
    byId("share-ready").hidden = byId("share-address").hidden = true;
    byId("share-searching").hidden = false;
    byId("share-check").textContent = "";
    byId("share-dialog").showModal();
    base = await findAddress();
    show();
  });
  const useTyped = async () => {
    const host = byId("share-host").value.trim();
    const check = byId("share-check");
    const parts = IPV4.exec(host);
    if (!parts || parts.slice(1).some((part) => Number(part) > 255) || isLocal(withPort(host))) {
      check.textContent = t("Write four numbers separated by dots, such as 192.168.1.20.");
      return;
    }
    check.textContent = t("Checking");
    if (!(await isThisProgram(withPort(host)))) {
      check.textContent = t("This program does not answer at that address. Check the number, and that BIND_ADDRESS is not 127.0.0.1.");
      return;
    }
    savedHost(host);
    check.textContent = "";
    base = withPort(host);
    show();
  };
  byId("share-use").addEventListener("click", useTyped);
  byId("share-host").addEventListener("keydown", (event) => {
    if (event.key === "Enter") useTyped();
  });
  byId("share-copy").addEventListener("click", (event) => copyText(byId("share-link").value, event.target));
  byId("share-link").addEventListener("focus", (event) => event.target.select());
}
