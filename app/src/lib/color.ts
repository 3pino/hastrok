// Colours. Lines keep theirs as `#rrggbb`; they are chosen in OKLCH, and on a dark paper their lightness alone
// is turned over.

/** Lightness 0 to 1, chroma from 0 (grey) to about 0.4, hue in degrees. */
export type Lch = { l: number; c: number; h: number };

export const isHex = (value: unknown): value is string => typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value);

function linear({ l, c, h }: Lch): number[] {
  const a = c * Math.cos((h * Math.PI) / 180);
  const b = c * Math.sin((h * Math.PI) / 180);
  const x = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const y = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const z = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
    -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
    -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
  ];
}

const shows = (color: Lch) => linear(color).every((v) => v >= -1e-4 && v <= 1.0001);

const encode = (v: number) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);

/** A colour the screen cannot show keeps its lightness and hue and loses chroma. */
export function lchToHex(color: Lch): string {
  let shown = color;
  if (!shows(color)) {
    let low = 0;
    let high = color.c;
    for (let i = 0; i < 20; i++) {
      const middle = (low + high) / 2;
      if (shows({ ...color, c: middle })) low = middle;
      else high = middle;
    }
    shown = { ...color, c: low };
  }
  const byte = (v: number) => Math.round(Math.min(1, Math.max(0, encode(Math.max(0, v)))) * 255);
  return `#${linear(shown)
    .map((v) => byte(v).toString(16).padStart(2, '0'))
    .join('')}`;
}

export function hexToLch(hex: string): Lch {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const v = parseInt(hex.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  const x = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const y = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const z = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const l = 0.2104542553 * x + 0.793617785 * y - 0.0040720468 * z;
  const a = 1.9779984951 * x - 2.428592205 * y + 0.4505937099 * z;
  const bb = 0.0259040371 * x + 0.7827717662 * y - 0.808675766 * z;
  return { l, c: Math.hypot(a, bb), h: (Math.atan2(bb, a) * 180) / Math.PI + (bb < 0 ? 360 : 0) };
}

/**
 * The numbers to show for a colour: the ones it was made with, when they are kept. `#rrggbb` cannot hold all of them,
 * and read back they come out a little off.
 */
export function lchOf(hex: string, made?: Lch): Lch {
  const gives = (color: Lch) => lchToHex(color) === hex.toLowerCase();
  if (made && gives(made)) return made;
  const exact = hexToLch(hex);
  // Made before they were kept: the round numbers of the steps that give the very same colour, when there are any.
  // A dull colour's hue is read back the furthest off
  const c = Math.round(exact.c * 200) / 200;
  const l = Math.round(exact.l * 100) / 100;
  for (const off of [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5]) {
    const round = { l, c, h: (Math.round(exact.h) + off + 360) % 360 };
    if (gives(round)) return round;
  }
  return exact;
}

/** Black or white, whichever shows on this colour. */
export const onColor = (hex: string) => (hexToLch(hex).l > 0.65 ? '#000000' : '#ffffff');

/** The yellow and the orange of before v0.0.2, too light to tell apart once turned over: shown as the new ones. */
const RENEWED: Record<string, string> = { '#fdd835': '#cb9e01', '#f29900': '#e07400' };

export const renewed = (color: string) => RENEWED[color.toLowerCase()] ?? color;

/** On a dark paper white goes to the darkest a line gets, and black to the lightest. */
const turned = (l: number) => 0.25 + (1 - l) * 0.75;

const darkened = new Map<string, string>();

/** The colour a line of `color` is shown in. */
export function shown(color: string, dark: boolean): string {
  const own = renewed(color);
  if (!dark || !isHex(own)) return own;
  let found = darkened.get(own);
  if (!found) {
    const lch = hexToLch(own);
    found = lchToHex({ ...lch, l: turned(lch.l) });
    darkened.set(own, found);
  }
  return found;
}
