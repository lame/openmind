// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import type { Platform } from '../../platform/platform.ts';
import { ana, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const HERE = '/api/v1/people/photo?person_id=per_5&photo_id=file_1';
const small = new Blob(['small'], { type: 'image/jpeg' });

const dee = (photo: string | null): Schemas['PersonRecord'] => ({
  person_id: 'per_5',
  details: { given_name: 'Dee', family_name: 'Moss', pronouns: '', born_on: null, language: null },
  archived: false,
  is_staff: false,
  contacts: [],
  guardians: [],
  dependents: [],
  tag_ids: [],
  levels: [],
  version: 5,
  photo,
});
const desk = {
  ...ana,
  permissions: [{ permission: 'people.view' }, { permission: 'people.edit' }],
};

/** A camera that works, and tells how often it is on. */
function working() {
  const was = { on: 0, facing: '' };
  const camera: Platform['camera'] = (_, facing) => {
    was.on += 1;
    was.facing = facing;
    return Promise.resolve(() => {
      was.on -= 1;
    });
  };
  return { was, portrait: () => Promise.resolve(small), camera };
}

const choose = (file: File) => {
  const field = screen.getByLabelText(/Or choose a picture/);
  Object.defineProperty(field, 'files', { value: [file] });
  fireEvent.change(field);
};
const posts = (sent: ReturnType<typeof open>) =>
  sent.map(({ path }) => path).filter((path) => path.includes('photo'));

it('takes the photo of a client at the desk, and turns the camera off', async () => {
  const { was, ...device } = working();
  const answers = {
    '/api/v1/me': desk,
    '/api/v1/people/one': dee(null),
    '/api/v1/people/photo': { photo: HERE },
  };
  const sent = open('/clients/per_5', answers, device);
  expect(await screen.findByText('DM')).toBeTruthy();
  await press('Add a photo: Dee Moss');
  expect(screen.getByText(/Ask them first/)).toBeTruthy();
  // Two quick taps are one photo.
  const take = await screen.findByRole('button', { name: 'Take the photo' });
  fireEvent.click(take);
  fireEvent.click(take);
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(posts(sent)).toEqual(['/api/v1/people/photo?person_id=per_5']);
  expect(was).toEqual({ on: 0, facing: 'environment' });
});

it('takes a file where there is no camera, and says when it cannot be read', async () => {
  const sent = open('/clients/per_5', {
    '/api/v1/me': desk,
    '/api/v1/people/one': dee(null),
    '/api/v1/people/photo': { photo: HERE },
  });
  await press('Add a photo: Dee Moss');
  expect(await screen.findByText(/The camera can’t be used here/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Take the photo' })).toBeNull();
  choose(new File(['words'], 'notes.txt'));
  expect(await screen.findByText(/can’t be read/)).toBeTruthy();
  expect(posts(sent)).toEqual([]);
});

it('stays open when the photo was not kept', async () => {
  const { was, ...device } = working();
  open(
    '/clients/per_5',
    {
      '/api/v1/me': desk,
      '/api/v1/people/one': dee(null),
      '/api/v1/people/photo': refused('not_allowed'),
    },
    device,
  );
  await press('Add a photo: Dee Moss');
  await press('Take the photo');
  expect(await within(screen.getByRole('dialog')).findByRole('alert')).toBeTruthy();
  expect(was.on).toBe(1);
});

it('shows a photo, the letters when it does not load, and removes it', async () => {
  const sent = open('/clients/per_5', {
    '/api/v1/me': desk,
    '/api/v1/people/one': dee(HERE),
    '/api/v1/people/photo/remove': {},
  });
  await screen.findByRole('button', { name: 'Change the photo: Dee Moss' });
  const picture = document.querySelector(`img[src="${HERE}"]`);
  expect(picture).not.toBeNull();
  if (picture !== null) {
    fireEvent.error(picture);
  }
  expect(screen.getByText('DM')).toBeTruthy();
  await press('Change the photo: Dee Moss');
  await press('Remove the photo');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({
      path: '/api/v1/people/photo/remove',
      input: { person_id: 'per_5' },
    });
  });
});

it('lets a client keep their own photo, and that of a child', async () => {
  const { was, ...device } = working();
  const sent = open(
    '/account',
    {
      '/api/v1/me': ana,
      '/api/v1/me/photos': {
        items: [
          { person_id: 'per_1', given_name: 'Ana', family_name: 'Diaz', photo: null },
          { person_id: 'per_7', given_name: 'Eli', family_name: 'Diaz', photo: HERE },
        ],
      },
      '/api/v1/me/photo': { photo: HERE },
    },
    device,
  );
  await press('Change the photo: Eli Diaz');
  await press('Take the photo');
  await waitFor(() => {
    expect(posts(sent)).toEqual(['/api/v1/me/photo?person_id=per_7']);
  });
  expect(was.facing).toBe('user');
});
