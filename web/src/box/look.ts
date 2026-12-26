import { readableOn } from '../domain/color.ts';
import type { BoxLook } from './messages.ts';

const FONTS: Readonly<Record<BoxLook['font'], string>> = {
  sans: 'Arial, Helvetica, sans-serif',
  serif: 'Georgia, "Times New Roman", serif',
  system: 'system-ui, sans-serif',
};

/** The look for our own part and for the form of Stripe. */
export interface Drawn {
  readonly css: Readonly<Record<string, string>>;
  readonly form: {
    readonly labels: 'above' | 'floating';
    readonly variables: Readonly<Record<string, string>>;
  };
}

/** `undefined` for a look in which the text could not be read. The box then keeps its own. */
export function draw(look: BoxLook): Drawn | undefined {
  const { text, background, corner, fontSize } = look;
  if (readableOn(text, background) !== text) {
    return undefined;
  }
  const accent = readableOn(look.accent, background) ?? text;
  const isLight = readableOn('#000000', background) === '#000000';
  const [radius, size, font] = [`${corner}px`, `${fontSize}px`, FONTS[look.font]];
  return {
    css: {
      'color-scheme': isLight ? 'light' : 'dark',
      '--paper': background,
      '--ink': text,
      '--quiet': text,
      '--line': `color-mix(in srgb, ${text} 25%, ${background})`,
      '--accent': accent,
      '--on-accent': readableOn(background, accent) ?? background,
      '--corner': radius,
      'font-size': size,
      'font-family': font,
    },
    form: {
      labels: look.labels === 'above' ? 'above' : 'floating',
      variables: {
        colorText: text,
        colorBackground: background,
        colorPrimary: accent,
        borderRadius: radius,
        fontSizeBase: size,
        fontFamily: font,
      },
    },
  };
}
