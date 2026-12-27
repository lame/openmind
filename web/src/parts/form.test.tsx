// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, expect, it } from 'vitest';
import type { Typed } from '../domain/typed.ts';
import { Select } from '../ui/field.tsx';
import { WordsProvider } from '../ui/words.ts';
import { ChoicesField, Form, TextField } from './form.tsx';

afterEach(cleanup);

/** The end is needed once there is a beginning, and a gift needs a name. */
const needs = (typed: Typed) => [
  ...(typed.text('from') === '' ? [] : ['until']),
  ...(typed.text('kind') === 'gift' ? ['name', 'days'] : []),
];

function Fields({ from }: { from: string }) {
  const [kind, setKind] = useState('plain');
  return (
    <>
      <TextField name="from" label="From" value={from} />
      <TextField name="until" label="Until" />
      <Select
        name="kind"
        label="Kind"
        value={kind}
        choices={[
          ['plain', 'Plain'],
          ['gift', 'Gift'],
        ]}
        onPick={setKind}
      />
      {kind === 'gift' && (
        <>
          <TextField name="name" label="Name" />
          <ChoicesField name="days" label="Days" kind="any" chosen={[]} choices={[['1', 'Mon']]} />
        </>
      )}
    </>
  );
}

const show = (from: string) =>
  render(
    <WordsProvider value={{ needed: '* Needed', typed: '', keepOn: '', closeAnyway: '', show: '' }}>
      <Form
        acting={{ busy: false, failure: undefined }}
        submit="Send"
        needs={needs}
        onSend={() => undefined}
      >
        <Fields from={from} />
      </Form>
    </WordsProvider>,
  );
const isNeeded = (label: string) => screen.getByLabelText(label).hasAttribute('required');

it('marks what is needed with what the form shows at first', () => {
  show('Monday');
  expect(isNeeded('Until')).toBe(true);
});

it('follows what is typed and picked', async () => {
  show('');
  expect(isNeeded('Until')).toBe(false);
  fireEvent.input(screen.getByLabelText('From'), { target: { value: 'Monday' } });
  expect(isNeeded('Until')).toBe(true);
  fireEvent.input(screen.getByLabelText('Kind'), { target: { value: 'gift' } });
  fireEvent.change(screen.getByLabelText('Kind'), { target: { value: 'gift' } });
  expect(await screen.findByLabelText('Name')).toHaveProperty('required', true);
  const group = screen.getByRole('group', { name: 'Days' });
  const told = group.getAttribute('aria-describedby') ?? '';
  expect(document.getElementById(told)?.textContent).toBe('* Needed');
});
