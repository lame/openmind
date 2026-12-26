// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { film, hub, mats } from '../../testing/harbour-posts.ts';
import { alertText, open, press, refused, type } from '../../testing/screen.tsx';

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
  const [describe] = await screen.findAllByRole('button', { name: 'Describe it' });
  fireEvent.click(describe ?? document.body);
  await type('What it shows, for people who cannot see it', 'A dozen mats');
  await type('People in it', 'agreed');
  await press('Save');
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
  const [, remove] = await screen.findAllByRole('button', { name: 'Remove' });
  fireEvent.click(remove ?? document.body);
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toMatchObject([
      { media_id: 'med_1', alt_text: 'A dozen mats', people: 'agreed', version: 1 },
      { media_id: film.media_id },
    ]);
  });
});
