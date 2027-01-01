// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Failure } from '../api/client.ts';
import { hold, type Rule, type Rules } from '../domain/rules/rules.ts';
import type { Typed } from '../domain/typed.ts';
import { ChoicesField, Form, SelectField, TextField, wrongIn } from './form.tsx';
import { found } from './use-rules.ts';

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const rules: Rules = {
  kinds: { email: { pattern: '^[^@ ]+@[^@ ]+[.][^@ ]+$', most: 30 } },
  shared: {},
  paths: {},
};
const rule: Rule = {
  is: 'fields',
  of: {
    plan: {
      is: 'fields',
      of: {
        email: { is: 'kind', kind: 'email' },
        name: { is: 'line', least: 1, most: 5 },
        seats: { is: 'whole', least: 1, most: 20 },
        minutes: { is: 'whole', least: 1, most: 1440 },
        fee: { is: 'money', least: 0, most: 100_000 },
        kept: { is: 'whole', least: 5, most: 2880 },
      },
    },
  },
};
const read = (typed: Typed) => ({
  plan: {
    email: typed.text('email'),
    name: typed.text('name'),
    seats: Number(typed.text('seats')) || 0,
    minutes: (Number(typed.text('minutes')) || 0) * 60,
    kept: (Number(typed.text('kept')) || 0) * 60,
    fee: Math.round((Number(typed.text('fee')) || 0) * 100),
  },
});

function open(failure?: Failure) {
  const sent: unknown[] = [];
  render(
    <Form
      acting={{ busy: false, failure }}
      submit="Send"
      check={(typed) => [
        ...(typed.text('days') === '' ? [found('days', 'missing')] : []),
        ...hold(rules, rule, read(typed)),
      ]}
      onSend={(typed) => {
        sent.push(read(typed));
      }}
    >
      <TextField name="email" label="Email" />
      <TextField name="name" label="Name" />
      <TextField name="seats" label="Seats" value="4" />
      <TextField name="minutes" label="Hours" value="1" />
      <TextField name="fee" label="Fee" value="0" />
      <TextField name="kept" label="Kept" value="2" />
      <SelectField name="kept.unit" label="Unit" value="hours" choices={[['hours', 'Hours']]} />
      <ChoicesField
        name="days"
        label="Days"
        kind="any"
        chosen={['1']}
        choices={[
          ['1', 'Mon'],
          ['2', 'Tue'],
        ]}
      />
    </Form>,
  );
  return sent;
}

const field = (label: string) => screen.getByLabelText(label);
const type = (label: string, value: string) => {
  fireEvent.input(field(label), { target: { value } });
};
/** Everything that was waiting for a moment has had it. */
const settle = () => act(() => vi.advanceTimersByTimeAsync(1000));
const leave = async (label: string) => {
  fireEvent.blur(field(label));
  await settle();
};
const isWrong = (label: string) => field(label).getAttribute('aria-invalid') === 'true';
const EMAIL = 'An email address looks like name@example.com.';

it('says nothing while someone types for the first time, and says it when they go on', async () => {
  open();
  type('Email', 'bo');
  await settle();
  expect(isWrong('Email')).toBe(false);
  await leave('Email');
  expect(isWrong('Email')).toBe(true);
  const told = field('Email').getAttribute('aria-describedby') ?? '';
  expect(document.getElementById(told)?.textContent).toBe(EMAIL);
});

it('takes it back with the letter that mends it, and waits again after that', async () => {
  open();
  type('Email', 'bo');
  await leave('Email');
  type('Email', 'bo@example.com');
  expect(isWrong('Email')).toBe(false);
  type('Email', 'bo@example');
  expect(isWrong('Email')).toBe(false);
  await leave('Email');
  expect(isWrong('Email')).toBe(true);
});

it('says at once that something is too long', () => {
  open();
  type('Name', 'Harbour');
  expect(isWrong('Name')).toBe(true);
  expect(screen.getByText('At most 5 letters fit here.')).toBeTruthy();
  type('Name', 'Harbo');
  expect(isWrong('Name')).toBe(false);
});

it('leaves a field alone that was only walked through', async () => {
  open();
  await leave('Email');
  await leave('Name');
  expect(screen.queryByText('This is missing.')).toBeNull();
});

it('says that something is missing after it was taken away', async () => {
  open();
  type('Name', 'Bo');
  type('Name', '');
  await leave('Name');
  expect(screen.getByText('This is missing.')).toBeTruthy();
});

it('moves nothing while a button is held down', async () => {
  open();
  type('Email', 'bo');
  fireEvent.pointerDown(screen.getByRole('button', { name: 'Send' }));
  await leave('Email');
  expect(isWrong('Email')).toBe(false);
  fireEvent.pointerUp(document.body);
  await settle();
  expect(isWrong('Email')).toBe(true);
});

it('is read aloud once, and not any more when it is mended', async () => {
  open();
  const heard = () => document.querySelector('[aria-live="polite"]')?.textContent;
  expect(heard()).toBe('');
  type('Email', 'bo');
  await leave('Email');
  await waitFor(() => {
    expect(heard()).toBe(`Email: ${EMAIL}`);
  });
  type('Email', 'bo@example.com');
  await settle();
  expect(heard()).toBe('');
});

it('sends nothing that is wrong, marks all of it and goes to the first', async () => {
  const sent = open();
  type('Seats', '21');
  fireEvent.click(screen.getByRole('button', { name: 'Send' }));
  await waitFor(() => {
    expect(document.activeElement).toBe(field('Email'));
  });
  expect(['Email', 'Name', 'Seats'].map(isWrong)).toEqual([true, true, true]);
  expect(screen.getByText('This has to be a whole number from 1 to 20.')).toBeTruthy();
  expect(screen.getByRole('alert')).toBeTruthy();
  expect(sent).toEqual([]);
  // Nothing typed is lost.
  expect(field('Seats')).toHaveProperty('value', '21');

  type('Seats', '20');
  type('Name', 'Bo');
  type('Email', 'bo@example.com');
  expect(screen.queryByRole('alert')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Send' }));
  expect(sent).toMatchObject([{ plan: { email: 'bo@example.com', name: 'Bo', seats: 20 } }]);
});

it('waits until someone leaves a group of boxes, not only one of them', async () => {
  open();
  const [first, second] = [field('Mon'), field('Tue')];
  fireEvent.click(first);
  fireEvent.blur(first, { relatedTarget: second });
  await settle();
  expect(screen.queryByText('This is missing.')).toBeNull();
  fireEvent.blur(second);
  await settle();
  expect(screen.getByText('This is missing.')).toBeTruthy();
});

it('keeps what the server said until that field is changed', async () => {
  open(wrongIn([{ field: 'plan.name', code: 'taken' }]));
  expect(isWrong('Name')).toBe(true);
  type('Email', 'bo@example.com');
  await leave('Email');
  expect(isWrong('Name')).toBe(true);
  expect(screen.queryByRole('alert')).not.toBeNull();
  type('Name', 'Bo');
  expect(isWrong('Name')).toBe(false);
  expect(screen.queryByRole('alert')).toBeNull();
});

it.each([
  ['Hours', '25', 'This is more than fits here.'],
  ['Kept', '0', 'This is less than is needed here.'],
  ['Fee', 'ten', 'Write an amount, such as 12.50.'],
  ['Fee', '1000.50', 'This is more than fits here.'],
])('says what is wrong with %s in the unit it is typed in: %s', async (label, text, said) => {
  open();
  type(label, text);
  await leave(label);
  expect(screen.getByText(said)).toBeTruthy();
});

it('says that half a day is none, though the browser never tells that it was typed', async () => {
  open();
  const reads = (badInput: boolean) =>
    Object.defineProperty(field('Fee'), 'validity', { value: { badInput }, configurable: true });
  reads(true);
  await leave('Fee');
  expect(isWrong('Fee')).toBe(true);
  reads(false);
  await leave('Fee');
  expect(isWrong('Fee')).toBe(false);
});
