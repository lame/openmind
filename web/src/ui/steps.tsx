import { type ReactNode, useEffect, useId, useRef } from 'react';
import style from './steps.module.css';

/** All steps of something long, and where one is. Those that can be opened are buttons. */
export function StepList({
  label,
  titles,
  at,
  canOpen,
  onOpen,
}: {
  label: string;
  titles: readonly string[];
  at: number;
  canOpen: (step: number) => boolean;
  onOpen: (step: number) => void;
}) {
  return (
    <nav aria-label={label}>
      <ol className={style['steps']}>
        {titles.map((title, step) => (
          <li key={title}>
            {step !== at && canOpen(step) ? (
              <button
                type="button"
                className={style['step']}
                onClick={() => {
                  onOpen(step);
                }}
              >
                {title}
              </button>
            ) : (
              <span className={style['step']} aria-current={step === at ? 'step' : undefined}>
                {title}
              </span>
            )}
          </li>
        ))}
      </ol>
    </nav>
  );
}

/**
 * The fields of one step. The others stay, with what was typed, but out of sight and out of reach of
 * the keyboard.
 */
export function StepPart({
  step,
  title,
  isOpen,
  isLed,
  children,
}: {
  step: number;
  title: string;
  isOpen: boolean;
  /** Someone went to it, so the keyboard goes along. */
  isLed: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (isOpen && isLed) {
      heading.current?.focus();
    }
  }, [isOpen, isLed]);
  return (
    <div
      role="group"
      aria-labelledby={id}
      data-step={step}
      hidden={!isOpen}
      className={style['part']}
    >
      <h3 id={id} ref={heading} tabIndex={-1} className={style['title']}>
        {title}
      </h3>
      {children}
    </div>
  );
}

const stepOf = (field: Element | null | undefined): number | null => {
  const step = field?.closest('[data-step]')?.getAttribute('data-step');
  return step == null ? null : Number(step);
};

/** The step that the first field with a mistake is in. */
export const stepOfWrong = (form: HTMLFormElement): number | null =>
  stepOf(form.querySelector('[data-wrong]'));

/** Whether a field stands in a step, by its own name or that of what it is a part of. */
export const isInStep = (form: HTMLFormElement, step: number, name: string): boolean =>
  [...form.elements].some((field) => {
    const own = field.getAttribute('name') ?? '';
    return (own === name || own.startsWith(`${name}.`)) && stepOf(field) === step;
  });
