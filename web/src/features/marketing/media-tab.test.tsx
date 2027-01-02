// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { film, hub, mats } from '../../testing/harbour-posts.ts';
import { alertText, NEVER, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const at = (step: string) => `/api/v1/marketing/media/${step}`;

async function pick(name: string, kind: string): Promise<void> {
  const file = new File(['bytes'], name, { type: kind });
  fireEvent.change(await screen.findByLabelText('File'), { target: { files: [file] } });
}

it('adds a picture under the name of its file', async () => {
  const sent = open('/marketing/media', { ...hub([]), [at('file')]: mats });
  await press('Add a picture or video');
  await press('Add it');
  expect(await screen.findByText('Please pick a file.')).toBeTruthy();
  await pick('IMG 1.jpg', 'image/jpeg');
  await press('Add it');
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
  expect(sent.map(({ path }) => path)).toEqual([`${at('file')}?title=IMG+1`]);
});

it('says why a video was not taken', async () => {
  const notTaken = refused('wrong_fields', [{ field: 'clip', code: 'wrong_form' }]);
  open('/marketing/media', {
    ...hub([]),
    [at('clips/start')]: { upload_id: 'fil_1', part_bytes: 3, parts: 2 },
    [at('clips/part')]: {},
    [at('clips/finish')]: notTaken,
  });
  await press('Add a picture or video');
  await pick('drone.mp4', 'video/mp4');
  await press('Add it');
  expect(await alertText()).toContain('notes where it was filmed');
});

it('describes a picture, and removes one', async () => {
  const sent = open('/marketing/media', { ...hub([]), [at('change')]: {}, [at('remove')]: {} });
  await press('Describe it: Mats');
  await type('What it shows, for people who cannot see it', 'A dozen mats');
  await type('People in it', 'agreed');
  await press('Save');
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
  await press('Remove: Stretching');
  expect(
    await screen.findByText('It will be deleted for good. Emails that went out no longer show it.'),
  ).toBeTruthy();
  await press('Remove');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toMatchObject([
      { media_id: 'med_1', alt_text: 'A dozen mats', people: 'agreed', version: 1 },
      { media_id: film.media_id },
    ]);
  });
});

const many = [
  { ...mats, tags: ['props', 'morning'] },
  { ...film, tags: ['class'] },
  ...['3', '4', '5', '6', '7'].map((number) => ({
    ...mats,
    media_id: `med_${number}`,
    title: `Door ${number}`,
    alt_text: '',
  })),
];

it('finds pictures by what is written about them', async () => {
  open('/marketing/media', { ...hub([]), '/api/v1/marketing/media': { items: many } });
  await type('Find a picture or video', 'MATS morning');
  expect(await screen.findByText('1 fits.')).toBeTruthy();
  expect(screen.queryByText('Door 3')).toBeNull();
  await type('Find a picture or video', 'nothing like it');
  expect(await screen.findByText('0 fit.')).toBeTruthy();
  await type('Find a picture or video', '');
  expect(await screen.findByText('Door 3')).toBeTruthy();
});

it('keeps what was picked for a post while others are looked for', async () => {
  const sent = open('/marketing/posts', { ...hub([]), '/api/v1/marketing/media': { items: many } });
  await press('Write a post');
  await press('Door 3');
  await type('Find a picture or video', 'class');
  expect(await screen.findByRole('button', { name: 'Stretching' })).toBeTruthy();
  expect(screen.getByText('1 fits.')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Door 3, 1' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Mats' })).toBeNull();
  await press('Door 3, 1');
  expect(screen.getByRole('button', { name: 'Door 3' })).toBeTruthy();
  const goesOn = fireEvent.keyDown(screen.getByLabelText('Find a picture or video'), {
    key: 'Enter',
  });
  expect(goesOn).toBe(false);
  expect(sent).toEqual([]);
});

it('tags a picture', async () => {
  const sent = open('/marketing/media', {
    ...hub([]),
    '/api/v1/marketing/media': { items: many },
    [at('change')]: {},
  });
  await press('Describe it: Mats');
  expect(await screen.findByText(/Used most so far: class, morning, props\./)).toBeTruthy();
  await type('Tags', 'props, Evening light,');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ tags: ['props', 'Evening light'] });
  });
});

it('says at once that a picture is too large', async () => {
  const sent = open('/marketing/media', hub([]));
  await press('Add a picture or video');
  const file = new File([new Uint8Array(10 * 1024 * 1024 + 1)], 'big.png', { type: 'image/png' });
  fireEvent.change(await screen.findByLabelText('File'), { target: { files: [file] } });
  await press('Add it');
  expect(await screen.findByText('That is too large to send.')).toBeTruthy();
  expect(sent).toEqual([]);
});

it('stays open while a file is on its way', async () => {
  // It never answers.
  open('/marketing/media', { ...hub([]), [at('file')]: NEVER });
  await press('Add a picture or video');
  await pick('mats.jpg', 'image/jpeg');
  await press('Add it');
  expect(await screen.findByRole('status')).toBeTruthy();
  fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));
  expect(screen.getByRole('dialog')).toBeTruthy();
  // Pressed often enough, a browser closes it by itself.
  screen.getByRole<HTMLDialogElement>('dialog').close();
  await waitFor(() => {
    expect(screen.getByRole<HTMLDialogElement>('dialog').open).toBe(true);
  });
});
