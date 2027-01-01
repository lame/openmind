// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { attendance, eve, reporting, retention, sale } from '../../testing/harbour-reports.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const WITH_MONEY = ['reports.view', 'people.view', 'money.view'] as const;
const LAST_30 = 'from=2026-12-07&until=2027-01-05';
const pick = async (label: string, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};
/** What stands under the name of one number. */
const figure = async (name: string): Promise<HTMLElement> => {
  const term = await screen.findByText(name, { selector: 'dt' });
  return term.parentElement ?? term;
};
const follow = async (name: string | RegExp) => {
  fireEvent.click(await screen.findByRole('link', { name }));
};

it('shows each number with what it counts and what it was before', async () => {
  open('/reports', reporting());
  const visits = await figure('Visits to classes');
  expect(visits.textContent).toContain('30');
  expect(visits.textContent).toContain('Before: 1,200');
  expect(visits.textContent).toContain('Each time someone came to a class.');
  expect((await figure('Places used')).textContent).toContain('75%');
  expect(screen.getByText('December 7, 2026 to January 5, 2027')).toBeTruthy();
  expect(screen.getByText(/^Compared with November 7, 2026 to/)).toBeTruthy();
  // Nobody gives private sessions here, so nothing is said of them.
  expect(screen.queryByText('Private sessions')).toBeNull();
  expect(screen.getByText(/^12 more visits in these days were brought over/)).toBeTruthy();
  expect(screen.getByRole('row', { name: /^Tuesday, 9:30 AM 4 30 75%/ })).toBeTruthy();
  // A month without places has no percentage.
  expect(screen.getByRole('row', { name: 'January 2027 4 30' })).toBeTruthy();
});

it('says until when it counted once that is more than a minute ago', async () => {
  const old = { counted_until: '2027-01-05T13:40:00Z' };
  const paths = reporting();
  const own = '/api/v1/reports/attendance';
  open('/reports', { ...paths, [own]: { ...attendance, ...old } });
  expect(await screen.findByText(/^Counted up to .* Newer changes follow\.$/)).toBeTruthy();
  cleanup();
  open('/reports', paths);
  await figure('Visits to classes');
  expect(screen.queryByText(/^Counted up to/)).toBeNull();
});

it('opens the people behind a number, and goes back', async () => {
  const asked = `/api/v1/reports/people?${LAST_30}&number=new_clients&service_id=svc_1`;
  open('/reports?view=stay', {
    ...reporting(),
    '/api/v1/reports/people': refused('wrong_fields'),
    [asked]: {
      items: [{ ...eve, times: 1 }],
      has_more: false,
      counted_until: attendance.counted_until,
    },
  });
  await follow('5. Who is new: Slow Flow');
  const title = await screen.findByRole('heading', { name: 'Who is new' });
  expect(document.activeElement).toBe(title);
  expect(document.title).toBe('Who is new · Reports · Harbour Yoga');
  const line = await screen.findByRole('listitem');
  expect(line.textContent).toContain('January 4, 2027');
  expect(within(line).getByRole('link').getAttribute('href')).toBe('/clients/per_7');
  await follow('Back to the report');
  expect(await figure('Came back')).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'Reports' }));
});

it('goes on where a long list stopped', async () => {
  const people = `/api/v1/reports/people?${LAST_30}&number=visits`;
  const flo = { ...eve, person_id: 'per_8', given_name: 'Flo' };
  open('/reports?who=visits', {
    ...reporting(),
    [people]: { items: [eve], has_more: true, counted_until: attendance.counted_until },
    [`${people}&after_day=2027-01-04&after_person_id=per_7`]: {
      items: [flo],
      has_more: false,
      counted_until: attendance.counted_until,
    },
  });
  expect((await screen.findByRole('listitem')).textContent).toBe(
    'Eve Moss 3 times, last on January 4, 2027',
  );
  await press('Show more');
  const added = await screen.findByRole('link', { name: 'Flo Moss' });
  expect(document.activeElement).toBe(added);
  expect(screen.getAllByRole('listitem')).toHaveLength(2);
});

it('says how many came back, of those of whom it is known', async () => {
  open('/reports?view=stay', reporting());
  const back = await figure('Came back');
  expect(back.textContent).toContain('50%');
  expect(back.textContent).toContain('Before: None');
  expect((await figure('Did not come back')).textContent).toMatch(/^Did not come back2/);
  expect(
    screen.getByText(/^1 of the new clients had their first visit in the system/),
  ).toBeTruthy();
});

it('names nobody to who may not see clients', async () => {
  open('/reports?view=instructors', reporting(['reports.view']));
  const row = await screen.findByRole('row', { name: 'Bo Lin 4 30 75% 5 50%' });
  expect(within(row).queryByRole('link')).toBeNull();
});

it('asks for one studio, also one that has closed, and for all', async () => {
  const pier = {
    ...attendance,
    by_service: [],
    by_month: [],
    by_time: [],
    total: { ...attendance.total, filled_percent: null },
  };
  open('/reports', {
    ...reporting(),
    [`/api/v1/reports/attendance?${LAST_30}&studio_id=stu_2`]: pier,
  });
  await pick('Studio', 'stu_2');
  expect(await screen.findByText('No session was over in these days.')).toBeTruthy();
  expect((await figure('Places used')).textContent).toContain('None');
  await pick('Studio', '');
  expect(await screen.findByRole('row', { name: /Slow Flow/ })).toBeTruthy();
});

it('says when a link names a studio that is not for the reader', async () => {
  open('/reports?studio=stu_9', reporting());
  expect(
    await screen.findByText(/^You may not see the reports of the studio in this/),
  ).toBeTruthy();
});

it('says when a list can miss clients of some studios', async () => {
  open('/reports?who=class_visits', {
    ...reporting(),
    '/api/v1/me': {
      ...ana,
      permissions: [
        { permission: 'reports.view' },
        { permission: 'people.view', studio_id: 'stu_2' },
      ],
    },
  });
  expect(await screen.findByRole('heading', { name: 'Who came to classes' })).toBeTruthy();
  expect(screen.getByText(/^You may not see the clients of every studio/)).toBeTruthy();
});

it('takes days of one’s own, once they can be right', async () => {
  const own = '/api/v1/reports/attendance?from=2026-01-01&until=2026-12-31';
  open('/reports', {
    ...reporting(),
    [own]: {
      ...attendance,
      from: '2026-01-01',
      until: '2026-12-30',
      by_service: [],
    },
  });
  await pick('Days', 'own');
  await type('From', '2027-02-01');
  await press('Show');
  expect(screen.getByLabelText('To').getAttribute('aria-invalid')).toBe('true');
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByLabelText('To'));
  });
  await type('From', '2026-01-01');
  await type('To', '2026-12-31');
  await press('Show');
  expect(await screen.findByText('January 1, 2026 to December 30, 2026')).toBeTruthy();
  expect(await screen.findByText('No session was over in these days.')).toBeTruthy();
});

it.each([
  ['attendance', 'attendance', ["By class or service,'=Slow Flow,4,30,0,0,2,1,0,0,75"]],
  ['stay', 'clients-who-stay', ['The days before,,0,0,0,0,,0,0,18', ',Slow Flow,5,2,2,1,50']],
  ['sales', 'sales', ['By product,Ten visits,,3,450.00,10.00,25.00', ',Bo Lin,,,,,,,,,300.00']],
  ['instructors', 'instructors', ['Bo Lin,4,30,0,0,75,5,2,1,50']],
])('makes a file of %s', async (view, name, lines) => {
  const files: string[][] = [];
  open(`/reports?view=${view}`, reporting(WITH_MONEY), {
    saveText: (text, called) => {
      files.push([called, text]);
    },
  });
  await press('Download as a file');
  expect(files.map(([called]) => called)).toEqual([`${name}-2026-12-07-2027-01-05.csv`]);
  for (const line of lines) {
    expect(files[0]?.[1]).toContain(line);
  }
});

it('says so when nobody taught and nobody was new', async () => {
  const quiet = {
    ...reporting(),
    '/api/v1/reports/attendance': { ...attendance, by_instructor: [] },
    '/api/v1/reports/retention': { ...retention, by_service: [] },
  };
  open('/reports?view=instructors', quiet);
  expect(await screen.findByText('Nobody taught in these days.')).toBeTruthy();
  cleanup();
  open('/reports?view=stay', quiet);
  expect(await screen.findByText('Nobody came for the first time in these days.')).toBeTruthy();
});

it('is in the menu only for who may see it', async () => {
  open('/', reporting());
  expect(await screen.findByRole('link', { name: 'Reports' })).toBeTruthy();
  cleanup();
  open('/reports', reporting(['people.view']));
  await screen.findByText('There is no studio whose reports you may see.');
  await waitFor(() => {
    expect(screen.queryByRole('link', { name: 'Reports' })).toBeNull();
  });
});

it('shows what was sold only to who may see money', async () => {
  open('/reports?view=sales', reporting(WITH_MONEY));
  const sold = await figure('Sold');
  expect(sold.textContent).toContain('$450.00');
  expect(sold.textContent).toContain('Before: $400.00');
  expect((await figure('Number of sales')).textContent).toContain('6');
  // Nobody bought a gift card.
  expect(screen.queryByText('Gift cards sold')).toBeNull();
  expect(
    screen.getByRole('row', { name: /^Ten visits 3 \$450\.00.* \$25\.00.*Ten visits$/ }),
  ).toBeTruthy();
  expect(screen.getByRole('row', { name: 'Slow Flow $300.00' })).toBeTruthy();
  cleanup();
  open('/reports?view=sales', reporting());
  expect(await figure('Visits to classes')).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Sales' })).toBeNull();
  expect(document.title).toBe('Attendance · Reports · Harbour Yoga');
});

it('opens the sales behind a number, and goes on where the list stopped', async () => {
  const orders = `/api/v1/reports/orders?${LAST_30}&number=sold&product_id=prd_1`;
  const other = { ...sale, order_id: 'ord_2', number: 7, buyer_name: null };
  open('/reports?view=sales', {
    ...reporting(WITH_MONEY),
    [orders]: {
      currency: 'USD',
      items: [sale],
      has_more: true,
      counted_until: attendance.counted_until,
    },
    [`${orders}&below=1042`]: {
      currency: 'USD',
      items: [other],
      has_more: false,
      counted_until: attendance.counted_until,
    },
  });
  await follow('$450.00. What was sold: Ten visits');
  const title = await screen.findByRole('heading', { name: 'What was sold' });
  expect(document.activeElement).toBe(title);
  expect(await screen.findByText('Only Ten visits')).toBeTruthy();
  const line = await screen.findByRole('listitem');
  expect(line.textContent).toBe('Number 1042, Eve Moss $150.00, January 4, 2027');
  expect(within(line).getByRole('link').getAttribute('href')).toBe('/sales/ord_1');
  await press('Show more');
  const added = await screen.findByRole('link', { name: 'Number 7, no name given' });
  expect(document.activeElement).toBe(added);
  await follow('Back to the report');
  expect(await figure('Sold')).toBeTruthy();
});

it('shows what the sessions of each instructor brought in', async () => {
  open('/reports?view=instructors', reporting(WITH_MONEY));
  expect(await screen.findByRole('row', { name: 'Bo Lin $300.00' })).toBeTruthy();
});

it('sends the numbers by email to who wants them', async () => {
  const sent = open('/reports', { ...reporting(), '/api/v1/me/report-email/set': {} });
  await pick('How often', 'week');
  await pick('Studio in the email', 'stu_2');
  await waitFor(() => {
    expect(sent.filter(({ path }) => path.endsWith('/set')).map(({ input }) => input)).toEqual([
      { every: 'week', studio_id: null },
      { every: 'week', studio_id: 'stu_2' },
    ]);
  });
});

it('asks for one studio when the currencies differ', async () => {
  open('/reports?view=sales', {
    ...reporting(WITH_MONEY),
    '/api/v1/reports/sales': refused('two_currencies'),
  });
  expect(await screen.findByText(/different currencies/)).toBeTruthy();
});

it('does not show a choice of email that was not kept', async () => {
  open('/reports', {
    ...reporting(),
    '/api/v1/me/report-email/set': refused('not_allowed'),
  });
  await pick('How often', 'week');
  await screen.findByRole('alert');
  await waitFor(() => {
    expect(screen.getByLabelText<HTMLSelectElement>('How often').value).toBe('');
  });
});
