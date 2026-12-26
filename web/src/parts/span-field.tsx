import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { SelectField, TextField } from './form.tsx';

const UNITS = [
  ['days', 1440],
  ['hours', 60],
  ['minutes', 1],
] as const;

type Unit = (typeof UNITS)[number];
/** The largest one in which it is a whole number. */
const unitOf = (minutes: number): Unit =>
  minutes === 0 ? UNITS[1] : (UNITS.find(([, size]) => minutes % size === 0) ?? UNITS[2]);

/** Such as "12 hours". */
export function useSpanText(): (minutes: number) => string {
  const language = useLanguage();
  return (minutes) => {
    const [unit, size] = unitOf(minutes);
    const look = { style: 'unit', unit: NAMES[unit], unitDisplay: 'long' } as const;
    return new Intl.NumberFormat(language, look).format(minutes / size);
  };
}
const NAMES = { days: 'day', hours: 'hour', minutes: 'minute' } as const;

/** How long, in the largest unit in which it is a whole number. The server counts in minutes. */
export function SpanField({
  name,
  label,
  hint,
  minutes,
}: {
  name: string;
  label: string;
  hint?: string | undefined;
  minutes: number;
}) {
  const texts = useMessages().rulesPage;
  const [unit, size] = unitOf(minutes);
  return (
    <>
      <TextField name={name} type="number" label={label} hint={hint} value={minutes / size} />
      <SelectField
        name={`${name}.unit`}
        label={texts.unitOf(label)}
        value={unit}
        choices={UNITS.map(([one]) => [one, texts.units[one]])}
      />
    </>
  );
}

export function readSpan(typed: Typed, name: string): number {
  const unit = UNITS.find(([one]) => one === typed.text(`${name}.unit`));
  return typed.number(name) * (unit?.[1] ?? 1);
}
