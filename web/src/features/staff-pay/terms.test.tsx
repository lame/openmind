// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { typed } from '../../domain/typed.ts';
import { withPay } from '../../testing/harbour-pay.ts';
import { alertText, open, press, pressLast, type } from '../../testing/screen.tsx';
import { type Kind, misfitsOf, termsOf } from './read-terms.ts';

afterEach(cleanup);

const TERMS = '/staff-pay?view=terms';
const pick = (label: string, value: string) => {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
};
const agreed = { '/api/v1/pay/terms/agree': { agreement_id: 'agr_9' } };

it('shows what was agreed with everyone, and what does not count any more', async () => {
  open(TERMS, withPay());
  const bo = await screen.findByRole('region', { name: 'Bo Lin' });
  const [salary, taught, person] = within(bo).getAllByRole('listitem');
  expect(salary?.textContent).toContain('$52,000.00 a yearfrom February 1, 2027');
  expect(taught?.textContent).toContain('$40.00 for each hour taught · also for who missed it');
  expect(person?.textContent).toContain(
    '$8.00 for each person · at least $30.00 · at most $100.00Before · from June 1, 2026',
  );
  // What others took the place of is over.
  expect(within(person ?? bo).queryByRole('button')).toBeNull();
  const ana = screen.getByRole('region', { name: 'Ana Diaz' });
  expect(ana.textContent).toContain('Someone else has to change your own pay.');
  expect(within(ana).queryByRole('button')).toBeNull();
});

it('ends what counts, and takes back what has not begun', async () => {
  const sent = open(TERMS, withPay({ '/api/v1/pay/terms/end': {} }));
  await press('Take it back: $52,000.00 a year');
  await press('End it: $40.00 for each hour taught · also for who missed it');
  await type('Last day', '2027-01-31');
  await press('End it');
  expect(sent).toMatchObject([
    { input: { studio_id: 'stu_1', agreement_id: 'agr_3', until: '2027-01-31' } },
    { input: { studio_id: 'stu_1', agreement_id: 'agr_2', until: '2027-01-31' } },
  ]);
});

it('agrees a salary, without asking for what only classes have', async () => {
  const sent = open(TERMS, withPay(agreed));
  await press('Agree something: Bo Lin');
  expect(screen.queryByLabelText('For which classes')).toBeTruthy();
  pick('How it is paid', 'salary');
  expect(screen.queryByLabelText('For which classes')).toBeNull();
  await pressLast('Save');
  await alertText();
  expect(sent).toHaveLength(0);
  await type('For a year, in USD', '52000');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        studio_id: 'stu_1',
        person_id: 'per_2',
        service_id: null,
        terms: { type: 'salary', yearly: 5_200_000 },
        from: '2027-01-18',
      },
    },
  ]);
});

const read = (kind: Kind, fields: Record<string, string>) => {
  const form = new FormData();
  for (const [name, value] of Object.entries(fields)) {
    form.set(name, value);
  }
  const what = typed(form);
  return { misfits: misfitsOf(kind, what, 'USD'), terms: termsOf(kind, what, 'USD') };
};

it('reads every way to pay', () => {
  const bonus = { base: '50', above: '10', extra: '5', who: 'had_a_place' };
  expect(read('per_session', bonus)).toEqual({
    misfits: [],
    terms: {
      type: 'per_session',
      base: 5000,
      bonus: { above: 10, each: 500 },
      who: 'had_a_place',
    },
  });
  expect(read('per_session', { base: '50' }).terms).toMatchObject({ bonus: null, who: 'came' });
  expect(read('per_person', { each: '8', least: '30' }).terms).toEqual({
    type: 'per_person',
    each: 800,
    least: 3000,
    most: null,
    who: 'came',
  });
  expect(read('per_taught_hour', { rate: '40' }).terms).toMatchObject({ rate: 4000 });
  expect(read('hourly', { rate: '20,50' }).terms).toEqual({ type: 'hourly', rate: 2050 });
  expect(read('not_paid_here', {}).terms).toEqual({ type: 'not_paid_here' });
  expect(read('share', { share: '62.5', fees: '2,9', member_visit: '12' }).terms).toEqual({
    type: 'share',
    share: 6250,
    fees: 290,
    costs: 0,
    member_visit: 1200,
    least: 0,
  });
});

it('finds what cannot be read, and half a bonus', () => {
  expect(read('per_session', { base: 'much', above: '10' }).misfits).toEqual(['base', 'extra']);
  expect(read('per_session', { base: '50', extra: '5' }).misfits).toEqual(['above']);
  expect(read('per_session', { base: '50', above: 'ten', extra: '5' }).misfits).toEqual(['above']);
  expect(read('share', { share: '101', fees: '1.234' }).misfits).toEqual(['share', 'fees']);
});
