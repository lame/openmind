import { type CDPSession, expect, type Locator, type Page } from '@playwright/test';
import {
  book,
  type Cast,
  classOn,
  dayPlus,
  lastMonday,
  listAt,
  localDay,
  makeClient,
  makeService,
} from '../worker/journeys/cast.ts';
import { numberAt, textAt } from '../worker/studio.ts';
import { test } from './team.ts';
import { button } from './visitor.ts';

// How a session is moved in the calendar of the staff: with the mouse, the keys, a finger and with
// buttons, what is asked before it, and the way back.

/** Each test has a week of its own, so that no class of another one is in the way. */
const mondayAfter = (weeks: number): string => dayPlus(lastMonday(localDay()), 7 * (weeks + 1));

const dayName = (day: string): string =>
  new Intl.DateTimeFormat('en', {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
    timeZone: 'UTC',
  }).format(new Date(`${day}T00:00:00Z`));

const columnOf = (page: Page, day: string): Locator =>
  page.getByRole('group', { name: dayName(day), exact: true });

const middleOf = async (where: Locator): Promise<{ x: number; y: number; height: number }> => {
  const box = await where.boundingBox();
  if (box === null) {
    throw new Error('It has no place on the screen');
  }
  return { x: box.x + box.width / 2, y: box.y + box.height / 2, height: box.height };
};

/** What whoever listens has just been told. */
const heard = (page: Page, text: RegExp) =>
  expect(page.getByRole('status').filter({ hasText: text })).toHaveCount(1);

interface Planned {
  readonly name: string;
  readonly day: string;
  readonly time?: string;
  readonly instructor_id?: string;
}

/** An hour in the morning with room for five. */
async function planned({ owner, studio_id }: Cast, what: Planned): Promise<string> {
  const { name, day, time = '09:00', instructor_id } = what;
  const service_id = await makeService(owner, { name });
  return classOn(owner, {
    studio_id,
    service_id,
    day,
    time,
    capacity: 5,
    ...(instructor_id === undefined ? {} : { instructor_id }),
  });
}

async function bookedBy({ owner, studio_id }: Cast, session_id: string, name: string) {
  await book(owner, { studio_id, session_id, person_id: await makeClient(owner, name) });
}

/** Pulls with the mouse, by so many hours down and into another column. */
async function pull(page: Page, what: Locator, to: Locator, hours: number): Promise<void> {
  const from = await middleOf(what);
  const { x } = await middleOf(to);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 10, from.y, { steps: 2 });
  await page.mouse.move(x, from.y + hours * from.height, { steps: 8 });
}

test('a class nobody booked is moved with the mouse at once, and put back', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no mouse.');
  const { page, hands, cast, sitsDown } = desk;
  const tuesday = dayPlus(mondayAfter(2), 1);
  const wednesday = dayPlus(tuesday, 1);
  await planned(cast, { name: 'Mouse flow', day: tuesday });
  await sitsDown(cast.owner, `/calendar?view=week&day=${tuesday}`);
  await pull(page, button(page, /^9 Mouse flow/), columnOf(page, wednesday), 1.25);
  await page.mouse.up();
  await expect(
    columnOf(page, wednesday).getByRole('button', { name: /^10:15 Mouse flow/ }),
  ).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('complementary')).toHaveCount(0);
  await hands.press(button(page, 'Undo'));
  await expect(
    columnOf(page, tuesday).getByRole('button', { name: /^9 Mouse flow/ }),
  ).toBeVisible();
  await heard(page, /Put back/);
});

test('its lower edge makes a class longer, and Escape takes it back', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no mouse.');
  const { page, cast, sitsDown } = desk;
  const day = dayPlus(mondayAfter(3), 1);
  await planned(cast, { name: 'Edge flow', day });
  await sitsDown(cast.owner, `/calendar?view=week&day=${day}`);
  const session = button(page, /^9 Edge flow/);
  const pullEdge = async () => {
    const { x, y, height } = await middleOf(session);
    await page.mouse.move(x, y + height / 2 - 3);
    await page.mouse.down();
    await page.mouse.move(x, y + height, { steps: 6 });
  };
  await expect(session).toBeVisible();
  const before = await middleOf(session);
  await pullEdge();
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await expect(page.getByRole('complementary')).toHaveCount(0);
  expect((await middleOf(session)).height).toBeCloseTo(before.height, 0);
  await pullEdge();
  await page.mouse.up();
  await expect
    .poll(async () => (await middleOf(session)).height / before.height)
    .toBeCloseTo(1.5, 1);
});

test('the question says who is booked, leaves it when told so, and a move can be undone', async ({
  desk,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const day = dayPlus(mondayAfter(4), 1);
  const session = await planned(cast, { name: 'Asked flow', day });
  await bookedBy(cast, session, 'Gus');
  await bookedBy(cast, session, 'Hal');
  await sitsDown(cast.owner, `/calendar?view=day&day=${day}`);
  const lift = async () => {
    await hands.press(button(page, /^9 Asked flow/));
    await hands.press(
      page.getByRole('complementary').getByRole('button', { name: 'Move', exact: true }),
    );
  };
  await lift();
  await expect(button(page, 'Put it here')).toBeFocused();
  for (let step = 0; step < 4; step += 1) {
    await hands.press(button(page, 'Later'));
  }
  await heard(page, /10 – 11|10:00/);
  await check('a session that is held');
  await hands.press(button(page, 'Put it here'));
  const question = page.getByRole('dialog', { name: /Asked flow/ });
  await expect(question).toContainText('2 people booked');
  await expect(question).toContainText('email');
  await expect(question.getByRole('button', { name: 'Leave it' })).toBeFocused();
  await check('the question before a move');
  await hands.press(question.getByRole('button', { name: 'Leave it' }));
  await expect(button(page, /^9 Asked flow/)).toBeFocused();
  await lift();
  await hands.press(button(page, 'Later'));
  await hands.press(button(page, 'Put it here'));
  await hands.press(question.getByRole('button', { name: 'Move', exact: true }));
  await expect(button(page, /^9:15 Asked flow/)).toBeFocused();
  await heard(page, /2 emails go out in a minute/);
  await check('the way back after a move');
  await hands.press(button(page, 'Undo'));
  await expect(button(page, /^9 Asked flow/)).toBeVisible();
  await heard(page, /Nobody gets an email/);
});

test('the keys alone lift a class, move it past Sunday, and put it down', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no keys.');
  const { page, cast, sitsDown } = desk;
  const sunday = dayPlus(mondayAfter(5), 6);
  await planned(cast, { name: 'Keys flow', day: sunday });
  await sitsDown(cast.owner, `/calendar?view=week&day=${sunday}`);
  await button(page, /^9 Keys flow/).focus();
  await page.keyboard.press('Space');
  await expect(button(page, 'Put it here')).toBeFocused();
  await heard(page, /Keys flow is lifted/);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+ArrowDown');
  await heard(page, /9:15.*10:30/);
  await page.keyboard.press('ArrowRight');
  await expect(columnOf(page, dayPlus(sunday, 1))).toBeVisible();
  await page.keyboard.press('Enter');
  const moved = columnOf(page, dayPlus(sunday, 1)).getByRole('button', {
    name: /^9:15 Keys flow/,
  });
  await expect(moved).toBeFocused();
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Escape');
  await expect(moved).toBeFocused();
  await heard(page, /stays where it was/);
});

test('where its teacher is busy, a class stays where it was and says who is in the way', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no mouse.');
  const { page, cast, sitsDown } = desk;
  const day = dayPlus(mondayAfter(6), 1);
  const wren = await cast.hires('Wren', 'instructor');
  const { person_id: instructor_id } = wren;
  await planned(cast, { name: 'First flow', day, instructor_id });
  await planned(cast, { name: 'Second flow', day, time: '12:00', instructor_id });
  await sitsDown(cast.owner, `/calendar?view=week&day=${day}`);
  await pull(page, button(page, /^9 First flow/), columnOf(page, day), 2.75);
  await expect(page.getByText('Wren has Second flow then.').first()).toBeVisible();
  await page.mouse.up();
  await expect(button(page, /^9 First flow/)).toBeVisible();
  await expect(button(page, 'Undo')).toHaveCount(0);
});

/** A real finger, as the browser takes it from the screen. */
async function fingerOn(page: Page) {
  const client: CDPSession = await page.context().newCDPSession(page);
  const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', x = 0, y = 0) =>
    client.send('Input.dispatchTouchEvent', {
      type,
      touchPoints: type === 'touchEnd' ? [] : [{ x, y }],
    });
  return {
    down: (x: number, y: number) => send('touchStart', x, y),
    up: () => send('touchEnd'),
    slide: async (x: number, from: number, to: number) => {
      for (let step = 1; step <= 10; step += 1) {
        await send('touchMove', x, from + ((to - from) * step) / 10);
        await page.waitForTimeout(20);
      }
    },
  };
}

test('a finger that stays lifts a class, and one that swipes only scrolls', async ({
  desk,
  hasTouch,
  browserName,
}) => {
  test.skip(!hasTouch || browserName !== 'chromium', 'Only Chromium takes a finger from a test.');
  const { page, cast, sitsDown } = desk;
  const day = dayPlus(mondayAfter(7), 1);
  await planned(cast, { name: 'Finger flow', day, time: '11:00' });
  await sitsDown(cast.owner, `/calendar?view=day&day=${day}`);
  const session = button(page, /^11 Finger flow/);
  await expect(session).toBeVisible();
  const grid = page.getByRole('group', { name: 'Calendar' });
  const top = () => grid.evaluate((one) => one.scrollTop);
  const finger = await fingerOn(page);
  const first = await middleOf(session);
  const before = await top();
  await finger.down(first.x, first.y);
  await finger.slide(first.x, first.y, first.y - 120);
  await finger.up();
  await expect.poll(top).toBeGreaterThan(before + 50);
  await expect(session).toBeVisible();
  await expect(page.getByRole('complementary')).toHaveCount(0);
  // While a page still glides, a browser lets nobody stop it.
  // And until all has been read, what stands above the grid can still push it down.
  await page.reload({ waitUntil: 'networkidle' });
  await expect(session).toBeVisible();
  const { x, y, height } = await middleOf(session);
  await finger.down(x, y);
  await page.waitForTimeout(450);
  await finger.slide(x, y, y + height);
  await finger.up();
  await expect(button(page, /^12 Finger flow/)).toBeVisible();
  await expect(page.getByRole('complementary')).toHaveCount(0);
});

test('a press in an empty place plans there, and a copy comes at the next free time', async ({
  desk,
  hasTouch,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const day = dayPlus(mondayAfter(8), 1);
  await planned(cast, { name: 'Empty flow', day });
  await sitsDown(cast.owner, `/calendar?view=day&day=${day}`);
  const session = button(page, /^9 Empty flow/);
  await expect(session).toBeVisible();
  const { x, y, height } = await middleOf(session);
  // Two and a quarter hours below its middle, so within the half hour from 11:30 on.
  await (hasTouch
    ? page.touchscreen.tap(x, y + 2.25 * height)
    : page.mouse.click(x, y + 2.25 * height));
  const panel = page.getByRole('complementary', { name: 'Plan a class' });
  await expect(panel.getByLabel('Time')).toHaveValue('11:30');
  await expect(panel.getByLabel('Day')).toHaveValue(day);
  await panel.getByLabel('What').selectOption({ label: 'Empty flow' });
  await check('planning in an empty place');
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(button(page, /^11:30 Empty flow/)).toBeVisible();
  await hands.press(session);
  await hands.press(page.getByRole('complementary').getByRole('button', { name: 'Copy' }));
  await expect(panel.getByLabel('Time')).toHaveValue('10:00');
});

test('a whole series moves to the day before with its bookings, and comes back', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no mouse.');
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const friday = dayPlus(mondayAfter(9), 4);
  const service_id = await makeService(owner, { name: 'Series flow' });
  await owner.post('/api/v1/series/create', {
    studio_id,
    service_id,
    from: friday,
    repeats: { days: ['friday'], every_weeks: 1, until: dayPlus(friday, 14) },
    plan: { time: '09:00', minutes: 60, capacity: 5 },
  });
  const inWeek = async (day: string) => {
    const told = await owner.get('/api/v1/schedule/office', { studio_id, from: day, to: day });
    return listAt(told, 'items').map((_, at) => ({
      session_id: textAt(told, 'items', at, 'session_id'),
      service_id: textAt(told, 'items', at, 'service_id'),
      booked: numberAt(told, 'items', at, 'booked'),
    }));
  };
  const ofSeries = async (day: string) =>
    (await inWeek(day)).filter((one) => one.service_id === service_id);
  for (const [week, name] of [
    [0, 'Ada'],
    [7, 'Ben'],
  ] as const) {
    const [session] = await ofSeries(dayPlus(friday, week));
    await bookedBy(cast, session?.session_id ?? '', name);
  }
  await sitsDown(owner, `/calendar?view=week&day=${friday}`);
  const thursday = dayPlus(friday, -1);
  await pull(page, button(page, /^9 Series flow/), columnOf(page, thursday), 1);
  await page.mouse.up();
  const question = page.getByRole('dialog', { name: /Series flow/ });
  await hands.press(question.getByLabel(/^This one and all after it, 3 sessions, 2 bookings/));
  await expect(question).toContainText('2 bookings. Who is booked keeps the place');
  await check('the question before a series moves');
  await hands.press(question.getByRole('button', { name: 'Move', exact: true }));
  await expect(
    columnOf(page, thursday).getByRole('button', { name: /^10 Series flow/ }),
  ).toBeVisible();
  const booked = async (first: string) =>
    Promise.all([0, 7, 14].map(async (week) => (await ofSeries(dayPlus(first, week)))[0]?.booked));
  expect(await booked(thursday)).toEqual([1, 1, 0]);
  expect(await booked(friday)).toEqual([undefined, undefined, undefined]);
  await hands.press(button(page, 'Undo'));
  await expect(
    columnOf(page, friday).getByRole('button', { name: /^9 Series flow/ }),
  ).toBeVisible();
  await heard(page, /Nobody gets an email/);
  expect(await booked(friday)).toEqual([1, 1, 0]);
});

test('pulling over an empty span plans as long as the span', async ({ desk, hasTouch }) => {
  test.skip(hasTouch, 'On a phone a press plans, and a pull scrolls.');
  const { page, hands, cast, sitsDown } = desk;
  const monday = mondayAfter(10);
  await planned(cast, { name: 'Span flow', day: monday });
  await sitsDown(cast.owner, `/calendar?view=week&day=${monday}`);
  const session = button(page, /^9 Span flow/);
  await expect(session).toBeVisible();
  const { y, height } = await middleOf(session);
  const { x } = await middleOf(columnOf(page, dayPlus(monday, 2)));
  const nine = y - height / 2;
  await page.mouse.move(x, nine + 2 * height + 2);
  await page.mouse.down();
  await page.mouse.move(x, nine + 3.5 * height - 2, { steps: 8 });
  await page.mouse.up();
  const panel = page.getByRole('complementary', { name: 'Plan a class' });
  await expect(panel.getByLabel('Time')).toHaveValue('11:00');
  await expect(panel.getByLabel('Day')).toHaveValue(dayPlus(monday, 2));
  await panel.getByLabel('What').selectOption({ label: 'Span flow' });
  await expect(panel.getByLabel('Minutes')).toHaveValue('90');
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(button(page, /^11 Span flow/)).toBeVisible();
});
