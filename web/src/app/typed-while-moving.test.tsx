// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, ana, open, press, refused, type } from '../testing/screen.tsx';

afterEach(cleanup);

const company = {
  name: 'Harbour Yoga',
  default_language: 'en',
  brand: {},
  merchants: [],
  version: 7,
};

it('keeps what was typed when an action is refused with moving', async () => {
  open('/settings/company', {
    '/api/v1/me': {
      ...ana,
      permissions: [{ permission: 'company.edit', studio_id: null }],
    },
    '/api/v1/company': company,
    '/api/v1/company/change': refused('moving'),
  });
  await type('Name', 'Harbour');
  await press('Save');
  expect(await alertText()).toContain('moving right now');
  expect(screen.getByDisplayValue('Harbour')).toBeTruthy();
});
