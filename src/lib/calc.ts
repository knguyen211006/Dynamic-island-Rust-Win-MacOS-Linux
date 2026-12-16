// Safe arithmetic + unit/currency conversion for the Command Palette.
// NO eval()/Function — a small recursive-descent parser handles + - * / ^ ( ) and postfix %.

// ---------------------------------------------------------------- math

interface Node {
  value: number;
  /** True when the node is a bare percent literal such as `12%` (used for `a + b%`). */
  pct: boolean;
}

class Parser {
  private pos = 0;
  constructor(private readonly src: string) {}

  parse(): number {
    const n = this.expr();
    this.skipWs();
    if (this.pos < this.src.length) throw new Error(`Ký tự lạ: ${this.src[this.pos]}`);
    return n.value;
  }

  private skipWs(): void {
    while (this.pos < this.src.length && this.src[this.pos] === ' ') this.pos += 1;
  }

  private peek(): string {
    this.skipWs();
    return this.src[this.pos] ?? '';
  }

  // expr := term (('+' | '-') term)*
  private expr(): Node {
    let left = this.term();
    for (;;) {
      const op = this.peek();
      if (op !== '+' && op !== '-') return left;
      this.pos += 1;
      const right = this.term();
      // "100 + 10%" means 100 + 10% of 100 (calculator convention)
      const rv = right.pct ? (left.value * right.value) : right.value;
      left = { value: op === '+' ? left.value + rv : left.value - rv, pct: false };
    }
  }

  // term := power (('*' | '/') power)*
  private term(): Node {
    let left = this.power();
    for (;;) {
      const op = this.peek();
      if (op !== '*' && op !== '/') return left;
      this.pos += 1;
      const right = this.power();
      if (op === '/' && right.value === 0) throw new Error('Chia cho 0');
      left = { value: op === '*' ? left.value * right.value : left.value / right.value, pct: false };
    }
  }

  // power := unary ('^' power)?   (right associative)
  private power(): Node {
    const base = this.unary();
    if (this.peek() === '^') {
      this.pos += 1;
      const exp = this.power();
      return { value: Math.pow(base.value, exp.value), pct: false };
    }
    return base;
  }

  // unary := ('+' | '-') unary | postfix
  private unary(): Node {
    const c = this.peek();
    if (c === '-') {
      this.pos += 1;
      const n = this.unary();
      return { value: -n.value, pct: n.pct };
    }
    if (c === '+') {
      this.pos += 1;
      return this.unary();
    }
    return this.postfix();
  }

  // postfix := primary '%'*
  private postfix(): Node {
    let n = this.primary();
    while (this.peek() === '%') {
      this.pos += 1;
      n = { value: n.value / 100, pct: true };
    }
    return n;
  }

  // primary := number | '(' expr ')'
  private primary(): Node {
    const c = this.peek();
    if (c === '(') {
      this.pos += 1;
      const n = this.expr();
      if (this.peek() !== ')') throw new Error('Thiếu dấu )');
      this.pos += 1;
      return { value: n.value, pct: false };
    }
    const start = this.pos;
    while (this.pos < this.src.length && /[0-9.]/.test(this.src[this.pos])) this.pos += 1;
    if (start === this.pos) throw new Error('Biểu thức chưa hoàn chỉnh');
    const raw = this.src.slice(start, this.pos);
    if ((raw.match(/\./g) ?? []).length > 1) throw new Error('Số không hợp lệ');
    return { value: Number(raw), pct: false };
  }
}

/** Returns a number or null when the text is not a (complete) arithmetic expression. */
export function evaluateMath(input: string): number | null {
  const cleaned = input
    .toLowerCase()
    .replace(/(?<=[0-9)%\s])x(?=[0-9(\s])/g, '*')
    .replace(/×/g, '*')
    .replace(/÷/g, '/')
    .replace(/_/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  if (!cleaned) return null;
  if (!/^[0-9+\-*/^().%\s]+$/.test(cleaned)) return null;
  // Need at least one digit and one operator/percent/paren to be interesting.
  if (!/[0-9]/.test(cleaned) || !/[+\-*/^%()]/.test(cleaned.replace(/^[-+]/, ''))) return null;
  try {
    const v = new Parser(cleaned).parse();
    return Number.isFinite(v) ? v : null;
  } catch {
    return null;
  }
}

export function formatNumber(v: number): string {
  if (Number.isInteger(v) && Math.abs(v) < 1e15) return v.toLocaleString('en-US');
  const abs = Math.abs(v);
  if (abs !== 0 && (abs >= 1e15 || abs < 1e-6)) return v.toExponential(6);
  const rounded = Number(v.toPrecision(12));
  return rounded.toLocaleString('en-US', { maximumFractionDigits: 8 });
}

/** Plain copyable text (no thousands separators). */
export function plainNumber(v: number): string {
  if (Number.isInteger(v)) return String(v);
  return String(Number(v.toPrecision(12)));
}

// ---------------------------------------------------------------- conversion

type Category = 'length' | 'mass' | 'volume' | 'data' | 'time' | 'temp' | 'currency';

interface UnitDef {
  cat: Category;
  /** Multiplier to the category base unit (ignored for temperature). */
  f: number;
  label: string;
}

const UNITS: Record<string, UnitDef> = {};
function def(cat: Category, f: number, label: string, ...names: string[]): void {
  for (const n of names) UNITS[n] = { cat, f, label };
}

// length — base metre
def('length', 1, 'm', 'm', 'met', 'meter', 'meters', 'metre');
def('length', 1000, 'km', 'km', 'kilometer', 'kilometers');
def('length', 0.01, 'cm', 'cm');
def('length', 0.001, 'mm', 'mm');
def('length', 1609.344, 'mi', 'mi', 'mile', 'miles', 'dặm');
def('length', 0.3048, 'ft', 'ft', 'foot', 'feet');
def('length', 0.0254, 'in', 'in', 'inch', 'inches');
def('length', 0.9144, 'yd', 'yd', 'yard', 'yards');
// mass — base kilogram
def('mass', 1, 'kg', 'kg', 'kilogram', 'kilograms', 'kí', 'ký');
def('mass', 0.001, 'g', 'g', 'gram', 'grams');
def('mass', 0.45359237, 'lb', 'lb', 'lbs', 'pound', 'pounds');
def('mass', 0.028349523125, 'oz', 'oz', 'ounce', 'ounces');
def('mass', 1000, 't', 't', 'tấn', 'ton', 'tonne');
// volume — base litre
def('volume', 1, 'l', 'l', 'lit', 'liter', 'litre', 'lít');
def('volume', 0.001, 'ml', 'ml');
def('volume', 3.785411784, 'gal', 'gal', 'gallon', 'gallons');
def('volume', 0.2365882365, 'cup', 'cup', 'cups');
// data — base byte
def('data', 1, 'B', 'b', 'byte', 'bytes');
def('data', 1024, 'KB', 'kb');
def('data', 1024 ** 2, 'MB', 'mb');
def('data', 1024 ** 3, 'GB', 'gb');
def('data', 1024 ** 4, 'TB', 'tb');
// time — base second
def('time', 1, 's', 's', 'sec', 'second', 'seconds', 'giây');
def('time', 60, 'min', 'min', 'minute', 'minutes', 'phút');
def('time', 3600, 'h', 'h', 'hr', 'hour', 'hours', 'giờ');
def('time', 86400, 'd', 'd', 'day', 'days', 'ngày');
// temperature
def('temp', 1, '°C', 'c', '°c', 'celsius');
def('temp', 1, '°F', 'f', '°f', 'fahrenheit');
def('temp', 1, 'K', 'k', 'kelvin');

// currency — approximate reference rates: units per 1 USD (offline, indicative only)
const CURRENCY_PER_USD: Record<string, number> = {
  usd: 1,
  vnd: 25400,
  eur: 0.92,
  gbp: 0.79,
  jpy: 150,
  krw: 1370,
  cny: 7.25,
  aud: 1.52,
  sgd: 1.34,
  thb: 35.5,
};
for (const [code, perUsd] of Object.entries(CURRENCY_PER_USD)) {
  def('currency', 1 / perUsd, code.toUpperCase(), code);
}
UNITS['đ'] = UNITS['vnd'];
UNITS['dong'] = UNITS['vnd'];
UNITS['đồng'] = UNITS['vnd'];
UNITS['$'] = UNITS['usd'];

function toCelsius(v: number, unit: string): number {
  if (unit === 'f' || unit === '°f' || unit === 'fahrenheit') return ((v - 32) * 5) / 9;
  if (unit === 'k' || unit === 'kelvin') return v - 273.15;
  return v;
}

function fromCelsius(c: number, unit: string): number {
  if (unit === 'f' || unit === '°f' || unit === 'fahrenheit') return (c * 9) / 5 + 32;
  if (unit === 'k' || unit === 'kelvin') return c + 273.15;
  return c;
}

export interface ConversionResult {
  value: number;
  fromLabel: string;
  toLabel: string;
  amount: number;
  approx: boolean;
}

export function convertUnits(input: string): ConversionResult | null {
  const text = input.trim().toLowerCase().replace(/\s+/g, ' ');
  let m = /^(.+?) (?:to|sang|->|=>|=) (.+)$/.exec(text);
  if (!m) m = /^(.+?) in (.+)$/.exec(text);
  if (!m) return null;
  const left = m[1].trim();
  const toName = m[2].trim();
  const lm = /^(-?[0-9]+(?:\.[0-9]+)?)\s*([^\s0-9][^\s]*)$/.exec(left.replace(/,/g, ''));
  if (!lm) return null;
  const amount = Number(lm[1]);
  const fromName = lm[2];
  const from = UNITS[fromName];
  const to = UNITS[toName];
  if (!from || !to || from.cat !== to.cat || !Number.isFinite(amount)) return null;

  let value: number;
  if (from.cat === 'temp') {
    value = fromCelsius(toCelsius(amount, fromName), toName);
  } else {
    value = (amount * from.f) / to.f;
  }
  return {
    value,
    amount,
    fromLabel: from.label,
    toLabel: to.label,
    approx: from.cat === 'currency',
  };
}

export function formatConverted(v: number): string {
  if (Math.abs(v) >= 1000) return v.toLocaleString('en-US', { maximumFractionDigits: 2 });
  return String(Number(v.toPrecision(7)));
}

// ---------------------------------------------------------------- fuzzy

export function foldText(s: string): string {
  return s
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd');
}

/** Higher is better; -1 means no match. Input must already be folded. */
export function fuzzyScore(haystack: string, needle: string): number {
  if (!needle) return 0;
  const idx = haystack.indexOf(needle);
  if (idx >= 0) return 200 - Math.min(idx, 100) + (idx === 0 ? 40 : 0);
  let h = 0;
  let gaps = 0;
  let last = -1;
  for (let i = 0; i < needle.length; i += 1) {
    const found = haystack.indexOf(needle[i], h);
    if (found < 0) return -1;
    if (last >= 0) gaps += found - last - 1;
    last = found;
    h = found + 1;
  }
  return Math.max(1, 100 - gaps);
}
