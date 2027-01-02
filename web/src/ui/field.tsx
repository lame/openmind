import {
  type HTMLInputAutoCompleteAttribute,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import style from './field.module.css';
import { useWords } from './words.ts';

interface FieldFacts {
  readonly name: string;
  readonly label: string;
  readonly hint?: string | undefined;
  /** What is wrong with what was typed. */
  readonly wrong?: string | undefined;
  /** Its name stands before it where there is room, and not above it. */
  readonly inLine?: boolean | undefined;
  /** It may not stay empty. */
  readonly required?: boolean | undefined;
}

interface Ids {
  readonly id: string;
  readonly 'aria-describedby': string | undefined;
  readonly 'aria-invalid': boolean;
  readonly required: boolean;
}

/** The ids of what is said about a field, for whoever hears it. */
const saidAbout = (id: string, { hint, wrong }: FieldFacts): string | undefined =>
  [hint && `${id}-hint`, wrong && `${id}-wrong`].filter(Boolean).join(' ') || undefined;

const nameLook = ({ required = false }: FieldFacts): string | undefined =>
  style[required ? 'needed' : 'name'];

function Field({ facts, children }: { facts: FieldFacts; children: (ids: Ids) => ReactNode }) {
  const id = useId();
  const { hint, wrong, required = false, inLine = false } = facts;
  return (
    <div
      className={style[inLine ? 'inLine' : 'field']}
      data-wrong={wrong !== undefined || undefined}
    >
      <label className={nameLook(facts)} htmlFor={id}>
        {facts.label}
      </label>
      {hint !== undefined && (
        <span id={`${id}-hint`} className={style['hint']}>
          {hint}
        </span>
      )}
      {children({
        id,
        'aria-describedby': saidAbout(id, facts),
        'aria-invalid': wrong !== undefined,
        required,
      })}
      {wrong !== undefined && (
        <span id={`${id}-wrong`} className={style['wrong']}>
          {wrong}
        </span>
      )}
    </div>
  );
}

export interface InputFacts extends FieldFacts {
  readonly type?:
    | 'text'
    | 'email'
    | 'tel'
    | 'password'
    | 'number'
    | 'date'
    | 'time'
    | 'color'
    | 'search';
  readonly value?: string | number | undefined;
  readonly autoComplete?: HTMLInputAutoCompleteAttribute;
  readonly inputMode?: 'numeric' | 'text';
  /** To choose from, or to type something else. */
  readonly suggestions?: readonly string[];
  /** For what is not in a form. */
  readonly onType?: (text: string) => void;
  /** For what a key does here beside typing, such as Enter in a line that finds something. */
  readonly onKey?: (key: string) => void;
}

export function Input({
  type = 'text',
  value,
  autoComplete,
  inputMode,
  suggestions,
  onType,
  onKey,
  ...facts
}: InputFacts) {
  const list = useId();
  const words = useWords();
  const [isShown, setIsShown] = useState(false);
  return (
    <Field facts={facts}>
      {(ids) => (
        <>
          <input
            {...ids}
            className={style['input']}
            name={facts.name}
            type={isShown ? 'text' : type}
            {...(type === 'password' && {
              spellCheck: false,
              autoCapitalize: 'none',
            })}
            defaultValue={value}
            autoComplete={autoComplete}
            inputMode={inputMode}
            list={suggestions === undefined ? undefined : list}
            onChange={(event) => onType?.(event.target.value)}
            onKeyDown={(event) => {
              // What it finds is there already, so Enter must not send the form around it.
              if (type === 'search' && event.key === 'Enter') {
                event.preventDefault();
              }
              onKey?.(event.key);
            }}
          />
          {type === 'password' && (
            <button
              type="button"
              className={style['show']}
              aria-pressed={isShown}
              onClick={({ currentTarget }) => {
                setIsShown((before) => !before);
                // Sent as a plain text, a browser would keep it among what it suggests.
                currentTarget.form?.addEventListener(
                  'submit',
                  () => {
                    setIsShown(false);
                  },
                  { once: true },
                );
              }}
            >
              {words.show}
            </button>
          )}
          {suggestions !== undefined && (
            <datalist id={list}>
              {suggestions.map((one) => (
                <option key={one} value={one} />
              ))}
            </datalist>
          )}
        </>
      )}
    </Field>
  );
}

export function TextArea({
  value,
  ...facts
}: FieldFacts & { readonly value?: string | undefined }) {
  return (
    <Field facts={facts}>
      {(ids) => (
        <textarea
          {...ids}
          className={style['input']}
          name={facts.name}
          defaultValue={value}
          rows={4}
        />
      )}
    </Field>
  );
}

export function FileInput({
  accept,
  onPick,
  onPickAll,
  ...facts
}: FieldFacts & {
  readonly accept: string;
  readonly onPick?: (file: File | undefined) => void;
  /** All files of one pick, in order. The field is then empty again, for the same file or another. */
  readonly onPickAll?: (files: readonly File[]) => void;
}) {
  return (
    <Field facts={facts}>
      {(ids) => (
        <input
          {...ids}
          className={style['input']}
          name={facts.name}
          type="file"
          accept={accept}
          multiple={onPickAll !== undefined}
          onChange={(event) => {
            if (onPickAll === undefined) {
              onPick?.(event.target.files?.[0]);
              return;
            }
            const files = [...(event.target.files ?? [])];
            event.target.value = '';
            if (files.length > 0) {
              onPickAll(files);
            }
          }}
        />
      )}
    </Field>
  );
}

export type Choice = readonly [value: string, label: string];

export interface ChoiceGroup {
  readonly label: string;
  readonly choices: readonly Choice[];
}

export function Select({
  value,
  choices,
  groups,
  onPick,
  holds = false,
  ...facts
}: FieldFacts & {
  readonly value?: string | undefined;
  readonly choices: readonly Choice[];
  /** Choices under titles, such as two kinds of what one plans. */
  readonly groups?: readonly ChoiceGroup[];
  readonly onPick?: (value: string) => void;
  /** Shows what the page says at any time, for what is not in a form. */
  readonly holds?: boolean;
}) {
  // Some screens give back what was picked.
  const [first] = useState(value);
  return (
    <Field facts={facts}>
      {(ids) => (
        <select
          {...ids}
          className={style['input']}
          name={facts.name}
          {...(holds ? { value } : { defaultValue: value })}
          data-first={first}
          onChange={(event) => onPick?.(event.target.value)}
        >
          {choices.map(([one, label]) => (
            <option key={one} value={one}>
              {label}
            </option>
          ))}
          {groups?.map((group) => (
            <optgroup key={group.label} label={group.label}>
              {group.choices.map(([one, label]) => (
                <option key={one} value={one}>
                  {label}
                </option>
              ))}
            </optgroup>
          ))}
        </select>
      )}
    </Field>
  );
}

/** Several boxes or dots under one name. */
export function Choices({
  kind,
  chosen,
  choices,
  lang,
  onPick,
  holds = false,
  ...facts
}: FieldFacts & {
  readonly kind: 'one' | 'any';
  readonly chosen: readonly string[];
  /** Of the choices, where it may be another than that of the page. */
  readonly lang?: string;
  readonly choices: readonly Choice[];
  readonly onPick?: (value: string) => void;
  /** Shows what the page says at any time, for what is not in a form. */
  readonly holds?: boolean;
}) {
  const id = useId();
  const { hint, wrong, required = false } = facts;
  const words = useWords();
  // One dot can say it by itself. For boxes, one of which is enough, the group says it.
  const isSaid = required && kind === 'any';
  return (
    <fieldset
      className={style['field']}
      aria-labelledby={`${id}-name`}
      aria-describedby={
        [isSaid && `${id}-needed`, saidAbout(id, facts)].filter(Boolean).join(' ') || undefined
      }
      data-wrong={wrong !== undefined || undefined}
    >
      {/* Not a legend: in Safari one does not break its line when the page gets narrower. */}
      <span id={`${id}-name`} data-name className={nameLook(facts)}>
        {facts.label}
      </span>
      {isSaid && (
        <span id={`${id}-needed`} hidden>
          {words.needed}
        </span>
      )}
      {hint !== undefined && (
        <span id={`${id}-hint`} className={style['hint']}>
          {hint}
        </span>
      )}
      <div className={style['choices']} lang={lang}>
        {choices.map(([value, label]) => (
          <label key={value} className={style['choice']}>
            <input
              type={kind === 'one' ? 'radio' : 'checkbox'}
              name={facts.name}
              value={value}
              required={required && kind === 'one'}
              {...(holds
                ? { checked: chosen.includes(value) }
                : { defaultChecked: chosen.includes(value) })}
              onChange={() => onPick?.(value)}
            />
            {label}
          </label>
        ))}
      </div>
      {wrong !== undefined && (
        <span id={`${id}-wrong`} className={style['wrong']}>
          {wrong}
        </span>
      )}
    </fieldset>
  );
}

export function Tick({
  name,
  label,
  on,
  onTick,
}: {
  name: string;
  label: string;
  on: boolean;
  /** For what is not in a form. */
  onTick?: (isOn: boolean) => void;
}) {
  return (
    <label className={style['choice']}>
      <input
        type="checkbox"
        name={name}
        defaultChecked={on}
        onChange={(event) => onTick?.(event.target.checked)}
      />
      {label}
    </label>
  );
}

export function FormBody({ children }: { children: ReactNode }) {
  const words = useWords();
  return (
    <div className={style['form']}>
      {children}
      {/* Shown only where a field has the mark. Who hears the page is told at the field itself. */}
      <p className={style['mark']} aria-hidden="true">
        {words.needed}
      </p>
    </div>
  );
}

/** Says something to whoever hears the page. Empty until there is something, so that it is noticed. */
export const Heard = ({ children }: { children: string }) => (
  <div aria-live="polite" className={style['heard']}>
    {children}
  </div>
);

/** What a field is called on the page. */
export function labelOf(form: HTMLFormElement, name: string): string {
  const field = [...form.elements].find((one) => one.getAttribute('name') === name);
  const group = field?.closest('fieldset')?.querySelector(':scope > :is(legend, [data-name])');
  const own =
    field instanceof HTMLButtonElement
      ? null
      : form.querySelector(`label[for="${CSS.escape(field?.id ?? '')}"]`);
  return (own ?? group)?.textContent ?? '';
}

/** Goes to the first field that something is wrong with. */
export function toWrong(form: HTMLFormElement): void {
  form.querySelector<HTMLElement>('[data-wrong] :is(input, select, textarea, button)')?.focus();
}

/** How much was typed. Not read aloud with every letter. */
export function Count({ isOver, children }: { isOver: boolean; children: ReactNode }) {
  return <p className={style[isOver ? 'wrong' : 'hint']}>{children}</p>;
}

/** Fields that few need. They are sent with the form also while they are out of sight. */
export function More({
  title,
  isOpen,
  wrong,
  children,
}: {
  title: string;
  isOpen: boolean;
  /** What is wrong in it. Each new one opens it again. */
  wrong: unknown;
  children: ReactNode;
}) {
  const place = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    if (wrong !== undefined && place.current !== null) {
      place.current.open = true;
    }
  }, [wrong]);
  return (
    <details ref={place} className={style['more']} open={isOpen}>
      <summary>{title}</summary>
      <div className={style['inside']}>{children}</div>
    </details>
  );
}
