// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open } from '../../testing/screen.tsx';

afterEach(cleanup);

const said = (marketing_email: string) => ({ marketing_email, evidence: null, at: null });

it.each([
  ['unknown', false, true],
  ['granted', true, false],
] as const)('turns news by email from %s to the other', async (now, isOn, wanted) => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/consents': [said(now), said(wanted ? 'granted' : 'refused')],
    '/api/v1/me/consents/set': {},
  });
  const tick = await screen.findByLabelText<HTMLInputElement>('Send me news and offers by email');
  expect(tick.checked).toBe(isOn);
  fireEvent.click(tick);
  const form = tick.closest('form');
  if (form === null) {
    throw new Error('the tick is in a form');
  }
  fireEvent.submit(form);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ marketing_email: wanted });
  });
  expect(await screen.findByText('Saved.')).toBeTruthy();
});
