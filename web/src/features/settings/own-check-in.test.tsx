// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { bay, manager } from '../../testing/harbour-week.ts';
import { open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const RULES = '/api/v1/studios/booking-rules';
const rules = { opens_days: 60, remind_hours: 24 };
const at = (own_check_in: 'on' | 'off') => ({
  rules: { ...rules, own_check_in },
  version: 3,
  currency: 'USD',
});
const answers = {
  '/api/v1/me': { ...manager, permissions: [{ permission: 'offer.edit' as const }] },
  '/api/v1/places': { items: [bay] },
};
const ADDRESS = 'https://studio.example/here?studio=stu_1';

it('is turned on, and then shows what goes on the desk', async () => {
  const sent = open('/settings/check-in', {
    ...answers,
    [RULES]: [at('off'), at('on')],
    [`${RULES}/set`]: {},
  });
  expect(await screen.findByText('It is off')).toBeTruthy();
  expect(screen.queryByText(ADDRESS)).toBeNull();
  await press('Turn it on');
  expect(await screen.findByText(ADDRESS)).toBeTruthy();
  expect(screen.getByText('It is on')).toBeTruthy();
  expect(sent[0]?.input).toEqual({
    studio_id: 'stu_1',
    version: 3,
    rules: { ...rules, own_check_in: 'on' },
  });
});

it('prints the code, saves it and copies the address', async () => {
  const [print, saveCode, copy] = [
    vi.fn(),
    vi.fn(() => Promise.resolve(true)),
    vi.fn(() => Promise.resolve(true)),
  ];
  open('/settings/check-in', { ...answers, [RULES]: at('on') }, { print, saveCode, copy });
  await press('Print it');
  expect(print).toHaveBeenCalledOnce();
  await press('Save the code as a picture');
  expect(saveCode).toHaveBeenCalledOnce();
  await press('Copy the address');
  expect(copy).toHaveBeenCalledWith(ADDRESS);
});

it('says the address must match what clients use, before the print button', async () => {
  open('/settings/check-in', { ...answers, [RULES]: at('on') });
  const about = await screen.findByText(
    'Check that this is the address your clients use, because a printed code or a locked tag keeps it. If the address of your studio changes, make new ones.',
  );
  const print = screen.getByRole('button', { name: 'Print it' });
  expect(about.compareDocumentPosition(print) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});
