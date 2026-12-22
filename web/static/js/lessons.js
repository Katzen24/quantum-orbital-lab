import { element, rich } from "./format.js";
import { t } from "./i18n.js";

export const LESSONS = [
  {
    title: "A wave on a ball",
    link: "mode=harmonics&terms=4,2,1,0&shape=relief&oscillate=true",
    text: [
      "Pluck a guitar string and it moves in clean patterns, with still points in between. A ball can vibrate too, and its clean patterns are called spherical harmonics.",
      "Watch the surface swell and sink. The black lines never move.",
    ],
    tries: [
      ["A simple one", "mode=harmonics&terms=2,0,1,0&shape=relief&oscillate=true"],
      ["A busy one", "mode=harmonics&terms=9,5,1,0&shape=relief&oscillate=true&relief=0.25"],
    ],
  },
  {
    title: "Two numbers name each wave",
    link: "mode=harmonics&terms=5,3,1,0&shape=sphere",
    text: [
      "Count the black lines: there are $l = 5$. Of those, $m = 3$ go through the poles like meridians, and the other 2 go around like parallels.",
      "Drawn as lobes, the same wave becomes the shape you see in chemistry books.",
    ],
    tries: [
      ["The same wave as lobes", "mode=harmonics&terms=5,3,1,0"],
      ["Only parallels, m = 0", "mode=harmonics&terms=5,0,1,0&shape=sphere"],
      ["Only meridians, m = 5", "mode=harmonics&terms=5,5,1,0&shape=sphere"],
    ],
  },
  {
    title: "The electron is a cloud",
    link: "mode=hydrogen&n=2&l=1",
    replay: true,
    text: [
      "In a hydrogen atom the electron is a wave around the nucleus, and its shape is one of those harmonics. We can only say how likely it is to be at each place.",
      "Each dot is one measurement of an identical atom. One dot says little. Thousands of them draw the orbital.",
    ],
    tries: [
      ["Lowest state, 1s", "mode=hydrogen&n=1&l=0"],
      ["3d, two lobes and a ring", "mode=hydrogen&n=3&l=2"],
      ["3s, cut to see its layers", "mode=hydrogen&n=3&l=0&cut=true"],
    ],
  },
  {
    title: "Many electrons make shells",
    link: "mode=atoms&z=10",
    text: [
      "No two electrons can share the same state, so they fill the orbitals one after another and build shells. Here neon is cut open: 2 electrons inside, 8 outside.",
      "Neon's outer shell is full, so it hardly reacts. Sodium has one electron more, alone in a new shell, and reacts with water.",
    ],
    tries: [
      ["Sodium, one more electron", "mode=atoms&z=11"],
      ["Krypton, four shells", "mode=atoms&z=36&points=150000"],
      ["Neon and sodium together", "mode=atoms&z=10&b.mode=atoms&b.z=11"],
    ],
  },
  {
    title: "Where the model fails",
    link: "mode=atoms&z=79&points=150000",
    text: [
      "Gold has 79 protons. They pull its inner electrons so hard that these move at more than half the speed of light, and this simulator does not include relativity.",
      "Relativity is also part of why gold is yellow. A model that leaves it out draws a gold atom that is probably wrong, so the page says so.",
    ],
    tries: [
      ["Silver, take with caution", "mode=atoms&z=47&points=150000"],
      ["Oganesson, the heaviest", "mode=atoms&z=118&points=150000"],
      ["Back to a safe one: iron", "mode=atoms&z=26&points=150000"],
    ],
  },
];

export class Lessons {
  constructor(host, { open, close, replay }) {
    Object.assign(this, { host, open, close, replay, step: 0 });
  }

  start(step = 0) {
    this.step = step;
    const { link, replay } = LESSONS[step];
    this.show();
    this.open(link).then(() => replay && this.replay());
  }

  show() {
    const { title, text, tries } = LESSONS[this.step];
    const button = (label, action, className) => {
      const made = element("button", label, className);
      made.type = "button";
      made.addEventListener("click", action);
      return made;
    };
    const dots = element("div", undefined, "steps");
    dots.append(
      ...LESSONS.map((lesson, index) => {
        const dot = button(`${index + 1}`, () => this.start(index));
        dot.setAttribute("aria-label", t("Step {n}: {title}", { n: index + 1, title: t(lesson.title) }));
        dot.setAttribute("aria-current", index === this.step ? "step" : "false");
        return dot;
      }),
    );
    const experiments = element("div", undefined, "tries");
    experiments.append(element("h3", t("Try it")), ...tries.map(([label, link]) => button(t(label), () => this.open(link))));
    const last = this.step === LESSONS.length - 1;
    const moves = element("div", undefined, "moves");
    const back = button(t("Back"), () => this.start(this.step - 1));
    back.disabled = this.step === 0;
    moves.append(back, last ? button(t("Finish"), this.close, "primary") : button(t("Next"), () => this.start(this.step + 1), "primary"));
    this.host.replaceChildren(dots, element("h2", t(title)), ...text.map((part) => rich(t(part))), experiments, moves);
  }
}
