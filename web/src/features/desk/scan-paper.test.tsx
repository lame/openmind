// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import type { Platform } from '../../platform/platform.ts';
import { manager, office, tuesday } from '../../testing/harbour-week.ts';
import { NEVER, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const desk: Schemas['Me'] = {
  ...manager,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'people.view' },
    { permission: 'bookings.edit' },
  ],
};

const eve: Schemas['PersonLine'] = {
  person_id: 'per_5',
  given_name: 'Eve',
  family_name: 'Hill',
  email: 'eve@example.com',
  phone: null,
  tag_ids: [],
  archived: false,
};

const waiver: Schemas['MissingForm'] = {
  form_id: 'frm_1',
  edition: 2,
  kind: 'waiver',
  title: { en: 'Waiver' },
  before: '2027-01-05T14:30:00Z',
};

const here: Schemas['PersonAtDesk'] = {
  person: eve,
  passes: [],
  bookings: [],
  missing_forms: [waiver],
  to_scan: [],
};

const answers = {
  ...office,
  '/api/v1/me': desk,
  '/api/v1/desk/find': { items: [here] },
  '/api/v1/schedule/office': { items: [tuesday], time_zone: 'America/New_York' },
  '/api/v1/appointments/options/office': { items: [] },
  '/api/v1/appointments/requests': { items: [] },
  '/api/v1/appointments/standing': { items: [] },
  '/api/v1/people': { items: [eve], next: null },
  '/api/v1/people/forms/scan': { form_answer_id: 'fan_1', pages: 1 },
  '/api/v1/people/forms/on-paper': {},
};

const choose = (...files: readonly File[]) => {
  const field = screen.getByLabelText('Or choose pictures or PDFs from this device');
  Object.defineProperty(field, 'files', { value: files, configurable: true });
  fireEvent.change(field);
};

const scans = (sent: ReturnType<typeof open>) =>
  sent.filter(({ path }) => path.startsWith('/api/v1/people/forms/scan'));

const queryOf = (path: string): [string, string][] => [
  ...new URLSearchParams(path.split('?')[1] ?? '').entries(),
];

const closed = async () => {
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
};

it('takes pages from the camera and from files, in the order they were picked', async () => {
  const was = { on: 0, facing: '', size: '' };
  const given = [5, 7];
  let next = 0;
  const device: Partial<Platform> = {
    camera: (_, facing, size) => {
      was.on += 1;
      was.facing = facing;
      was.size = size;
      return Promise.resolve(() => {
        was.on -= 1;
      });
    },
    page: () => {
      const size = given[next] ?? 0;
      next += 1;
      return Promise.resolve(new Blob([new Uint8Array(size)]));
    },
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  expect(screen.getByRole('button', { name: 'Scan later: Waiver' })).toBeTruthy();
  await press('Take this page: Waiver');
  await screen.findByText('1 page');
  // It would throw the page away.
  expect(screen.queryByRole('button', { name: 'Scan later: Waiver' })).toBeNull();
  expect(was).toMatchObject({ on: 1, facing: 'environment', size: 'paper' });
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  choose(new File(['pdf!'], 'waiver.pdf', { type: 'application/pdf' }));
  await screen.findByText('3 pages');
  expect(scans(sent)).toEqual([]);
  await press('Keep 3 pages: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['person_id', 'per_5'],
    ['form_id', 'frm_1'],
    ['edition', '2'],
    ['sizes', '5,7,4'],
  ]);
  expect(was).toEqual({ on: 0, facing: 'environment', size: 'paper' });
});

it('takes the page at the press, while an earlier file is still being read', async () => {
  let finishFile: (blob: Blob) => void = () => undefined;
  const filePicture = new Promise<Blob>((resolve) => {
    finishFile = resolve;
  });
  const calledWith: (Blob | HTMLVideoElement)[] = [];
  const device: Partial<Platform> = {
    camera: () => Promise.resolve(() => undefined),
    page: (from) => {
      calledWith.push(from);
      return calledWith.length === 1 ? filePicture : Promise.resolve(new Blob(['12345']));
    },
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  await screen.findByRole('button', { name: 'Take this page: Waiver' });
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await waitFor(() => {
    expect(calledWith).toHaveLength(1);
  });
  await press('Take this page: Waiver');
  expect(calledWith).toHaveLength(2);
  expect(calledWith[1]).toBeInstanceOf(HTMLVideoElement);
  await act(async () => {
    finishFile(new Blob(['1234567']));
    await Promise.resolve();
  });
  await screen.findByText('2 pages');
  await press('Keep 2 pages: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '').at(-1)).toEqual(['sizes', '7,5']);
});

it('leaves a page that was taken out out of what is sent', async () => {
  let calls = 0;
  const device: Partial<Platform> = {
    page: () => {
      calls += 1;
      return Promise.resolve(new Blob([new Uint8Array(calls === 1 ? 10 : 4)]));
    },
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  choose(new File(['pdf!'], 'waiver.pdf', { type: 'application/pdf' }));
  await screen.findByText('2 pages');
  await press('Take out: Page 1, Waiver');
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['person_id', 'per_5'],
    ['form_id', 'frm_1'],
    ['edition', '2'],
    ['sizes', '4'],
  ]);
});

it('keeps the pages when the upload is refused, and sends the same again', async () => {
  const device: Partial<Platform> = {
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  const sent = open(
    '/today?person=per_5',
    {
      ...answers,
      '/api/v1/people/forms/scan': [refused('not_allowed'), { form_answer_id: 'fan_1', pages: 1 }],
    },
    device,
  );
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  expect(await within(screen.getByRole('dialog')).findByRole('alert')).toBeTruthy();
  expect(screen.getByText('1 page')).toBeTruthy();
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(2);
  const expected = [
    ['studio_id', 'stu_1'],
    ['person_id', 'per_5'],
    ['form_id', 'frm_1'],
    ['edition', '2'],
    ['sizes', '5'],
  ];
  expect(requests.map(({ path }) => queryOf(path))).toEqual([expected, expected]);
});

it('sends once when Keep is pressed twice quickly', async () => {
  const device: Partial<Platform> = {
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  const keep = await screen.findByRole('button', { name: 'Keep 1 page: Waiver' });
  fireEvent.click(keep);
  fireEvent.click(keep);
  await closed();
  expect(scans(sent)).toHaveLength(1);
});

it('says when there is no camera, and takes files instead', async () => {
  const device: Partial<Platform> = {
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  expect(
    await screen.findByText('The camera can’t be used here. You can choose files instead.'),
  ).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Take this page: Waiver' })).toBeNull();
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  expect(scans(sent)).toHaveLength(1);
});

it('refuses to send pages that are over 10 MB together', async () => {
  const big = new Blob(['x']);
  Object.defineProperty(big, 'size', { value: 11 * 1024 * 1024 });
  const device: Partial<Platform> = {
    page: () => Promise.resolve(big),
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  expect(
    await screen.findByText(
      'Together the pages are over 10 MB. Take some out, and add them afterwards.',
    ),
  ).toBeTruthy();
  const keep = screen.getByRole('button', { name: 'Keep 1 page: Waiver' });
  expect(keep.getAttribute('aria-disabled')).toBe('true');
  fireEvent.click(keep);
  expect(scans(sent)).toEqual([]);
});

it('refuses more than 30 pages of one form', async () => {
  const files = Array.from(
    { length: 31 },
    (_, index) => new File(['pdf'], `page-${index + 1}.pdf`, { type: 'application/pdf' }),
  );
  const sent = open('/today?person=per_5', answers);
  await press('Scan the paper: Waiver');
  choose(...files);
  expect(await screen.findByText('31 pages')).toBeTruthy();
  expect(await screen.findByText('A form can have 30 pages at most.')).toBeTruthy();
  const keep = screen.getByRole('button', { name: 'Keep 31 pages: Waiver' });
  expect(keep.getAttribute('aria-disabled')).toBe('true');
  fireEvent.click(keep);
  expect(scans(sent)).toEqual([]);
});

it('says when a picture can’t be read, and still adds the others of the pick', async () => {
  let calls = 0;
  const device: Partial<Platform> = {
    page: () => {
      calls += 1;
      return Promise.resolve(calls === 1 ? null : new Blob(['12345']));
    },
  };
  const sent = open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  choose(
    new File(['bad'], 'bad.jpg', { type: 'image/jpeg' }),
    new File(['good'], 'good.jpg', { type: 'image/jpeg' }),
  );
  expect(await screen.findByText('This picture can’t be read. Try another one.')).toBeTruthy();
  expect(await screen.findByText('1 page')).toBeTruthy();
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['person_id', 'per_5'],
    ['form_id', 'frm_1'],
    ['edition', '2'],
    ['sizes', '5'],
  ]);
});

it('holds the pages still while they are being sent', async () => {
  const device: Partial<Platform> = {
    camera: () => Promise.resolve(() => undefined),
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  const sent = open(
    '/today?person=per_5',
    { ...answers, '/api/v1/people/forms/scan': NEVER },
    device,
  );
  await press('Scan the paper: Waiver');
  await press('Take this page: Waiver');
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await waitFor(() => {
    expect(scans(sent)).toHaveLength(1);
  });
  const dialog = screen.getByRole('dialog');
  const field = within(dialog).getByLabelText('Or choose pictures or PDFs from this device');
  const held = field.closest('[inert]');
  expect(held?.hasAttribute('inert')).toBe(true);
  const camera = within(dialog).getByLabelText('What the camera sees');
  expect(held?.contains(camera)).toBe(true);
  expect(held?.contains(within(dialog).getByText('Page 1'))).toBe(true);
  expect(held?.contains(screen.getByRole('button', { name: 'Keep 1 page: Waiver' }))).toBe(false);
  expect(held?.contains(screen.getByRole('button', { name: 'Cancel: Waiver' }))).toBe(false);
  expect(held?.contains(within(dialog).getByRole('status'))).toBe(false);
});

it('does not let an upload from a closed dialog close the one opened again', async () => {
  let finish: (answer: { form_answer_id: string; pages: number }) => void = () => undefined;
  const upload = new Promise<{ form_answer_id: string; pages: number }>((resolve) => {
    finish = resolve;
  });
  const device: Partial<Platform> = {
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  const sent = open(
    '/today?person=per_5',
    { ...answers, '/api/v1/people/forms/scan': upload },
    device,
  );
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await waitFor(() => {
    expect(scans(sent)).toHaveLength(1);
  });
  await press('Cancel: Waiver');
  await closed();
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'again.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  await act(async () => {
    finish({ form_answer_id: 'fan_1', pages: 1 });
    await Promise.resolve();
  });
  expect(screen.getByRole('dialog')).toBeTruthy();
  expect(within(screen.getByRole('dialog')).getByRole('status').textContent).toBe('1 page');
});

it('takes a PDF with no type by its name', async () => {
  const sent = open('/today?person=per_5', answers);
  await press('Scan the paper: Waiver');
  choose(new File(['pdf!'], 'SCAN.PDF'));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '').at(-1)).toEqual(['sizes', '4']);
});

it('holds the dialog with pages, and Cancel closes it at once and turns the camera off', async () => {
  const was = { on: 0 };
  const device: Partial<Platform> = {
    camera: () => {
      was.on += 1;
      return Promise.resolve(() => {
        was.on -= 1;
      });
    },
    page: () => Promise.resolve(new Blob(['12345'])),
  };
  open('/today?person=per_5', answers, device);
  await press('Scan the paper: Waiver');
  choose(new File(['pic'], 'one.jpg', { type: 'image/jpeg' }));
  await screen.findByText('1 page');
  expect(was.on).toBe(1);
  const dialog = screen.getByRole('dialog');
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  expect(screen.getByRole('dialog')).toBeTruthy();
  await press('Cancel: Waiver');
  await closed();
  expect(was.on).toBe(0);
  await press('Scan the paper: Waiver');
  expect(within(screen.getByRole('dialog')).getByRole('status').textContent).toBe('');
  expect(screen.queryByRole('button', { name: 'Keep 1 page: Waiver' })).toBeNull();
});

it('scans a noted paper form, and has nothing to scan later', async () => {
  const scanned: Schemas['FormToScan'] = {
    form_answer_id: 'fan_1',
    title: { en: 'Waiver' },
    signed_at: '2027-01-05T13:00:00Z',
  };
  const sent = open('/today?person=per_5', {
    ...answers,
    '/api/v1/desk/find': { items: [{ ...here, missing_forms: [], to_scan: [scanned] }] },
  });
  expect(await screen.findByText('Scan missing')).toBeTruthy();
  expect(screen.getByText('Waiver')).toBeTruthy();
  await press('Scan the paper: Waiver');
  expect(screen.getByRole('dialog', { name: 'Scan the paper: Waiver, Eve Hill' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Scan later: Waiver' })).toBeNull();
  choose(new File(['pdf!'], 'waiver.pdf', { type: 'application/pdf' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['form_answer_id', 'fan_1'],
    ['sizes', '4'],
  ]);
});
