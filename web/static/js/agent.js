import { getJson } from "./api.js";
import { t } from "./i18n.js";
import { copyText } from "./share.js";

const byId = (id) => document.getElementById(id);
const PERIOD = 1500;

export class AgentFeed {
  constructor(open, describe) {
    Object.assign(this, { open, describe });
    this.version = null;
    byId("agents").addEventListener("click", () => byId("agents-dialog").showModal());
    for (const button of document.querySelectorAll("[data-copy]")) {
      button.addEventListener("click", () => copyText(byId(button.dataset.copy).textContent, button));
    }
    this.poll();
  }

  async poll() {
    if (byId("follow").checked && document.visibilityState === "visible") {
      try {
        const { version, link } = await getJson("api/agent");
        const isNew = this.version !== null && version !== this.version && link;
        this.version = version;
        if (isNew) {
          await this.open(link);
          this.announce();
        }
      } catch {
        this.version ??= 0;
      }
    }
    setTimeout(() => this.poll(), PERIOD);
  }

  announce() {
    const note = byId("agent-note");
    const text = t("now showing: {view}", { view: this.describe() });
    note.querySelector("span").textContent = text;
    note.hidden = false;
    byId("agent-last").textContent = `${t("Agent")}: ${text}`;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      note.hidden = true;
    }, 6000);
  }
}
