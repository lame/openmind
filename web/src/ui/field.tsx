import {
  type HTMLInputAutoCompleteAttribute,
  type ReactNode,
  useEffect,
  useId,
  useRef,
} from 'react';
import style from './field.module.css';

interface FieldFacts {
  readonly name: string;
  readonly label: string;
  readonly hint?: string | undefined;
  /** What is wrong with what was typed. */
  readonly wrong?: string | undefined;
}

interface Ids {
  readonly id: string;
  readonly 'aria-describedby': string | undefined;
  readonly 'aria-invalid': boolean;
}

function Field({ facts, children }: { facts: FieldFacts; children: (ids: Ids) => ReactNode }) {
  const id = useId();
  const { hint, wrong } = facts;
  const about = [hint && `${id}-hint`, wrong && `${id}-wrong`].filter(Boolean).join(' ');
  return (
    <div className={style['field']}>
      <label className={style['name']} htmlFor={id}>
        {facts.label}
      </label>
      {hint !== undefined && (
        <span id={`${id}-hint`} className={style['hint']}>
          {hint}
        </span>
      )}
      {children({
        id,
        'aria-describedby': about || undefined,
        'aria-invalid': wrong !== undefined,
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
  readonly required?: boolean;
  /** To choose from, or to type something else. */
  readonly suggestions?: readonly string[];
  /** For what is not in a form. */
  readonly onType?: (text: string) => void;
}

export function Input({
  type = 'text',
  value,
  autoComplete,
  inputMode,
  required = false,
  suggestions,
  onType,
  ...facts
}: InputFacts) {
  const list = useId();
  return (
    <Field facts={facts}>
      {(ids) => (
        <>
          <input
            {...ids}
            className={style['input']}
            name={facts.name}
            type={type}
            defaultValue={value}
            autoComplete={autoComplete}
            inputMode={inputMode}
            required={required}
            list={suggestions === undefined ? undefined : list}
            onChange={(event) => onType?.(event.target.value)}
            onKeyDown={(event) => {
              // What it finds is there already, so Enter must not send the form around it.
              if (type === 'search' && event.key === 'Enter') {
                event.preventDefault();
              }
            }}
          />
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

export function FileInput({ accept, ...facts }: FieldFacts & { readonly accept: string }) {
  return (
    <Field facts={facts}>
      {(ids) => (
        <input {...ids} className={style['input']} name={facts.name} type="file" accept={accept} />
      )}
    </Field>
  );
}

export type Choice = readonly [value: string, label: string];

export function Select({
  value,
  choices,
  onPick,
  ...facts
}: FieldFacts & {
  readonly value?: string | undefined;
  readonly choices: readonly Choice[];
  readonly onPick?: (value: string) => void;
}) {
  return (
    <Field facts={facts}>
      {(ids) => (
        <select
          {...ids}
          className={style['input']}
          name={facts.name}
          defaultValue={value}
          onChange={(event) => onPick?.(event.target.value)}
        >
          {choices.map(([one, label]) => (
            <option key={one} value={one}>
              {label}
            </option>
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
  ...facts
}: FieldFacts & {
  readonly kind: 'one' | 'any';
  readonly chosen: readonly string[];
  /** Of the choices, where it may be another than that of the page. */
  readonly lang?: string;
  readonly choices: readonly Choice[];
  readonly onPick?: (value: string) => void;
}) {
  return (
    <fieldset className={style['field']}>
      <legend className={style['name']}>{facts.label}</legend>
      {facts.hint !== undefined && <span className={style['hint']}>{facts.hint}</span>}
      <div className={style['choices']} lang={lang}>
        {choices.map(([value, label]) => (
          <label key={value} className={style['choice']}>
            <input
              type={kind === 'one' ? 'radio' : 'checkbox'}
              name={facts.name}
              value={value}
              defaultChecked={chosen.includes(value)}
              onChange={() => onPick?.(value)}
            />
            {label}
          </label>
        ))}
      </div>
      {facts.wrong !== undefined && <span className={style['wrong']}>{facts.wrong}</span>}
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
  return <div className={style['form']}>{children}</div>;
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
