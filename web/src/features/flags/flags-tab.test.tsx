// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { flagHub, gradual, having, heading, never } from '../../testing/harbour-flags.ts';
import { open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const show = (flags: Parameters<typeof flagHub>[0], answers = {}) =>
  open('/marketing/flags', { ...flagHub(flags), ...answers });
const CREATE = '/api/v1/flags/create';

it('says what visitors get now, and finds a flag by its words', async () => {
  const unset = { ...heading, key: 'banner', name: 'Banner', tags: [], live: never };
  show([having({ otherwise: gradual }), unset]);
  expect(
    await screen.findByText(/^10% have Breathe now, the others As it is\. Everyone/),
  ).toBeTruthy();
  expect(screen.getByText('It was never set here, so it decides nothing yet.')).toBeTruthy();
  fireEvent.input(screen.getByLabelText('Find a flag'), { target: { value: 'home' } });
  expect(screen.queryByText('Banner')).toBeNull();
  fireEvent.input(screen.getByLabelText('Find a flag'), { target: { value: 'nothing' } });
  expect(screen.getByText('No flag has these words.')).toBeTruthy();
});

it('makes a switch without asking for its values', async () => {
  const sent = show([], { [CREATE]: {} });
  await press('Make a flag');
  await type('Key', 'new-booking');
  await type('Name', 'New booking');
  await type('Tags', 'booking, home');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      key: 'new-booking',
      name: 'New booking',
      description: '',
      purpose: 'release',
      value_kind: 'switch',
      variations: [],
      for_sites: false,
      tags: ['booking', 'home'],
    });
  });
});

it('sends no value that is no number', async () => {
  const sent = show([], { [CREATE]: {} });
  await press('Make a flag');
  await type('Key', 'classes-shown');
  await type('Name', 'Classes shown');
  await type('Its values are', 'number');
  const value = async (number: number, key: string, text: string) => {
    const one = within(await screen.findByRole('group', { name: `Variation ${number}` }));
    fireEvent.change(one.getByLabelText('Key'), { target: { value: key } });
    fireEvent.change(one.getByLabelText('Value'), { target: { value: text } });
  };
  await value(1, 'few', '3');
  await value(2, 'many', 'ten');
  await press('Save');
  expect(await screen.findByText(/Please check the variations/)).toBeTruthy();
  expect(sent).toEqual([]);
  await value(2, 'many', '10');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      variations: [
        { key: 'few', value: 3 },
        { key: 'many', value: 10 },
      ],
    });
  });
});
