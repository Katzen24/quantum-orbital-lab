const factorial = (n) => {
  let product = 1n;
  for (let i = 2n; i <= BigInt(n); i += 1n) product *= i;
  return product;
};
const choose = (n, k) => factorial(n) / (factorial(k) * factorial(n - k));
const gcd = (a, b) => (b ? gcd(b, a % b) : a < 0n ? -a : a);

function squareFactor(value) {
  let outside = 1n;
  let inside = value;
  for (let f = 2n; f * f <= inside; f += 1n) {
    while (inside % (f * f) === 0n) {
      inside /= f * f;
      outside *= f;
    }
  }
  return [outside, inside];
}

function polynomial(coefficients, variable, rising = false) {
  const parts = coefficients.map((value, power) => ({ value, power })).filter(({ value }) => value !== 0n);
  if (!rising) parts.reverse();
  return parts
    .map(({ value, power }, index) => {
      const size = value < 0n ? -value : value;
      const sign = value < 0n ? "-" : index ? "+" : "";
      const letter = power === 0 ? "" : power === 1 ? variable : variable.replace(/^(\\?\w+)/, `$1^{${power}}`);
      return `${sign}${size === 1n && power ? "" : size}${letter}`;
    })
    .join("");
}

function legendre(l, order) {
  const coefficients = Array(l - order + 1).fill(0n);
  for (let k = 0; 2 * k <= l - order; k += 1) {
    const power = l - 2 * k;
    const sign = k % 2 ? -1n : 1n;
    coefficients[power - order] =
      (sign * choose(l, k) * choose(2 * l - 2 * k, l) * factorial(power)) / factorial(power - order);
  }
  const common = coefficients.reduce(gcd, 0n);
  return { common, coefficients: coefficients.map((value) => value / common) };
}

export function harmonicParts(l, m, basis) {
  const order = Math.abs(m);
  const { common, coefficients } = legendre(l, order);
  let top = BigInt(2 * l + 1) * factorial(l - order) * common * common;
  let bottom = 4n * factorial(l + order) * 4n ** BigInt(l);
  if (basis === "real" && m) top *= 2n;
  const shared = gcd(top, bottom);
  top /= shared;
  bottom /= shared;
  const [outside, inside] = squareFactor(top * bottom);
  const reduced = gcd(outside, bottom);
  return {
    negative: basis === "complex" && m > 0 && m % 2 === 1,
    numerator: outside / reduced,
    denominator: bottom / reduced,
    inside,
    order,
    coefficients,
  };
}

export function harmonicTex(l, m, basis) {
  const { negative, numerator, denominator, inside, order, coefficients } = harmonicParts(l, m, basis);
  const front = denominator === 1n ? (numerator === 1n ? "" : `${numerator}`) : `\\frac{${numerator}}{${denominator}}`;
  const sine = order === 0 ? "" : order === 1 ? "\\sin\\theta\\," : `\\sin^{${order}}\\!\\theta\\,`;
  const terms = coefficients.filter((value) => value !== 0n).length;
  const body = l === order ? "" : polynomial(coefficients, "\\cos\\theta");
  const polar = terms > 1 ? `(${body})\\,` : `${body}\\,`;
  let turn = "";
  const angle = order === 1 ? "\\varphi" : `${order}\\varphi`;
  if (m && basis === "real") turn = m > 0 ? `\\cos ${angle}` : `\\sin ${angle}`;
  if (m && basis === "complex") turn = `e^{${m < 0 ? "-" : ""}${order === 1 ? "" : order}i\\varphi}`;
  return `${negative ? "-" : ""}${front}\\sqrt{\\frac{${inside}}{\\pi}}\\;${sine}${polar}${turn}`;
}

export function radialParts(n, l) {
  const degree = n - l - 1;
  const upper = 2 * l + 1;
  const coefficients = Array.from(
    { length: degree + 1 },
    (_, i) => ((i % 2 ? -1n : 1n) * choose(degree + upper, degree - i) * factorial(degree)) / factorial(i),
  );
  const common = coefficients.reduce(gcd, 0n);
  return coefficients.map((value) => value / common);
}

export function radialTex(n, l) {
  const coefficients = radialParts(n, l);
  const power = l === 0 ? "" : l === 1 ? "\\rho\\," : `\\rho^{${l}}`;
  const body = coefficients.length === 1 ? "" : `(${polynomial(coefficients, "\\rho", true)})\\,`;
  return `R_{${n}${n > 9 ? "," : ""}${l}} = C\\,${power}${body}e^{-\\rho/2}`;
}
