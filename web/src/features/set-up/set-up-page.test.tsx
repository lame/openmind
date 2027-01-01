// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

async function fill() {
  await type('Set-up code', 'ABCD-EFGH');
  await type('Name of the business', 'Harbour Yoga');
  await type('First name', 'Ana');
  await type('Email', 'ana@example.com');
}

it('sends what a new studio needs, with the time zone of this device', async () => {
  const sent = open('/set-up', {
    '/api/v1/set-up': { person_id: 'per_1', needs_name: false },
    '/api/v1/me': ana,
  });
  await fill();
  fireEvent.click(screen.getByLabelText('Private sessions only'));
  await press('Start');
  expect(await screen.findByRole('heading', { name: 'Staff side' })).toBeTruthy();
  expect(await screen.findByText('Your second factor is on.')).toBeTruthy();
  await press('Go on');
  expect(await screen.findByRole('heading', { name: 'Your account' })).toBeTruthy();
  expect(sent[0]?.input).toEqual({
    code: 'ABCD-EFGH',
    company_name: 'Harbour Yoga',
    studio_name: null,
    studio_style: 'private',
    owner: { given_name: 'Ana', family_name: '', email: 'ana@example.com' },
    language: 'en',
    time_zone: 'America/New_York',
    currency: 'USD',
  });
});

it('marks what the server found wrong, and keeps what was typed', async () => {
  const wrong = refused('wrong_fields', [{ field: 'owner.email', code: 'wrong_form' }]);
  open('/set-up', { '/api/v1/set-up': wrong });
  await fill();
  await press('Start');
  expect(await alertText()).toBe('Please look at the marked fields.');
  const email = screen.getByLabelText('Email');
  expect(email.getAttribute('aria-invalid')).toBe('true');
  expect(screen.getByText('This does not fit here.').id).toBe(
    email.getAttribute('aria-describedby'),
  );
  expect(screen.getByDisplayValue('Harbour Yoga')).toBeTruthy();
});

it('offers only currencies with cents', async () => {
  open('/set-up', {});
  const choice = await screen.findByLabelText('Currency');
  const codes = [...choice.querySelectorAll('option')].map(({ value }) => value);
  expect(codes).toEqual(expect.arrayContaining(['USD', 'EUR', 'COP']));
  expect(codes).not.toContain('JPY');
});
