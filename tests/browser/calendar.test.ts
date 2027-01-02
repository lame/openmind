import { expect, type Locator, type Page } from '@playwright/test';
import {
  aFutureDay,
  book,
  classOn,
  dayPlus,
  lastMonday,
  localDay,
  localTime,
  makeClient,
  makeService,
  soon,
} from '../worker/journeys/cast.ts';
import { privately } from './furnished.ts';
import { test } from './team.ts';
import { button } from './visitor.ts';

// What only a browser can tell about the calendar of the staff: that it fits, that the keys lead
// through it, and that the panel beside it keeps what one typed.

const line = (page: Page, text: string | RegExp) =>
  page.getByRole('listitem').filter({ hasText: text });

interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

async function boxOf(where: Locator): Promise<Box> {
  const box = await where.boundingBox();
  if (box === null) {
    throw new Error('It has no place on the screen');
  }
  return box;
}

/** The line above the grid, found by what stands on it. */
async function toolsLine(page: Page): Promise<Locator> {
  const period = page.getByRole('heading', { level: 2 });
  await expect(period).toBeVisible();
  return period.locator('..').locator('..');
}

/** The middle of each child that takes room, from top to bottom. */
const middlesOf = (where: Locator): Promise<number[]> =>
  where.locator('> *').evaluateAll((children) =>
    children.flatMap((one) => {
      const box = one.getBoundingClientRect();
      return box.height === 0 ? [] : [box.top + box.height / 2];
    }),
  );

/** How many lines the children stand in, one below another. */
async function lineCount(page: Page): Promise<number> {
  const middles = (await middlesOf(await toolsLine(page))).sort((a, b) => a - b);
  let count = 0;
  let last = Number.NEGATIVE_INFINITY;
  for (const at of middles) {
    if (at - last > 4) {
      count += 1;
      last = at;
    }
  }
  return count;
}

const overflows = (page: Page) =>
  page.evaluate(() => ({
    width: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    height: document.documentElement.scrollHeight - document.documentElement.clientHeight,
  }));

const waitForNoPageScroll = async (page: Page): Promise<void> => {
  await expect
    .poll(async () => {
      const over = await overflows(page);
      return Math.max(over.width, over.height);
    })
    .toBeLessThanOrEqual(0);
};

test('the week needs no scrolling on a wide screen, and its tools stand in one line', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'Only a wide screen shows the week.');
  const { page, cast, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const day = aFutureDay();
  const dawn = await makeService(owner, { name: 'Dawn flow' });
  const dusk = await makeService(owner, { name: 'Dusk flow' });
  await classOn(owner, { studio_id, service_id: dawn, day, time: '07:00', capacity: 5 });
  await classOn(owner, { studio_id, service_id: dusk, day, time: '19:00', capacity: 5 });
  await sitsDown(owner, `/calendar?view=week&day=${day}`);
  const grid = page.getByRole('group', { name: 'Calendar' });
  for (const size of [
    { width: 1440, height: 900 },
    { width: 1024, height: 768 },
  ]) {
    await page.setViewportSize(size);
    await expect.poll(() => lineCount(page), `${size.width}`).toBe(1);
    await waitForNoPageScroll(page);
    if (size.width === 1440) {
      await expect
        .poll(() => grid.evaluate((one) => one.scrollHeight <= one.clientHeight))
        .toBe(true);
    }
  }
});

test('the tools of the free hours stand in one line, on a phone in two, and the page fits', async ({
  desk,
  hasTouch,
}) => {
  const { page, cast, sitsDown } = desk;
  const day = aFutureDay();
  const teachers = [
    await cast.hires('Alexandra', 'instructor'),
    await cast.hires('Zed', 'instructor'),
  ];
  for (const { person_id } of teachers) {
    await privately(cast, person_id, day);
  }
  const sizes = hasTouch
    ? [{ width: 390, height: 844, lines: 2 }]
    : [
        { width: 1440, height: 900, lines: 1 },
        { width: 1024, height: 768, lines: 1 },
      ];
  for (const where of [
    `hours=${teachers[0]?.person_id ?? ''}`,
    `view=day&teacher=${teachers[0]?.person_id ?? ''}`,
    'view=week',
  ]) {
    await sitsDown(cast.owner, `/calendar?day=${day}&${where}`);
    await expect(page.getByLabel('Hours of').or(page.getByLabel('View')).first()).toBeVisible();
    await page.waitForLoadState('networkidle');
    for (const { lines, ...size } of sizes) {
      await page.setViewportSize(size);
      await expect.poll(() => lineCount(page), `${where} ${size.width}`).toBeLessThanOrEqual(lines);
      await waitForNoPageScroll(page);
    }
  }
});

test('on a phone the tools take at most two lines, the page fits, and things are large enough', async ({
  desk,
  hasTouch,
}) => {
  test.skip(!hasTouch, 'Only a phone has a finger.');
  const { page, cast, sitsDown } = desk;
  await page.setViewportSize({ width: 390, height: 844 });
  const { owner, studio_id } = cast;
  const day = aFutureDay();
  const morning = await makeService(owner, { name: 'Phone flow' });
  const afternoon = await makeService(owner, { name: 'Afternoon flow' });
  await classOn(owner, { studio_id, service_id: morning, day, time: '09:30', capacity: 5 });
  await classOn(owner, { studio_id, service_id: afternoon, day, time: '11:30', capacity: 5 });
  await sitsDown(owner, `/calendar?day=${day}`);
  await expect.poll(() => lineCount(page)).toBeLessThanOrEqual(2);
  await waitForNoPageScroll(page);
  const tools = await toolsLine(page);
  const controls = await tools
    .locator('button, select, input, a')
    .filter({ visible: true })
    .evaluateAll((all) => all.map((one) => one.getBoundingClientRect().height));
  expect(controls.length).toBeGreaterThan(0);
  for (const height of controls) {
    expect(height).toBeGreaterThanOrEqual(44);
  }
  for (const name of [/Phone flow/, /Afternoon flow/]) {
    const card = button(page, name);
    await expect(card).toBeVisible();
    expect((await boxOf(card)).height).toBeGreaterThanOrEqual(44);
  }
});

test('the keyboard reaches the grid once, moves with arrows, and opens and closes the panel', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no Tab key.');
  const { page, cast, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const monday = dayPlus(lastMonday(localDay()), 14);
  const service_id = await makeService(owner, { name: 'Key flow' });
  await classOn(owner, { studio_id, service_id, day: monday, time: '09:30', capacity: 5 });
  await classOn(owner, { studio_id, service_id, day: monday, time: '11:30', capacity: 5 });
  await classOn(owner, {
    studio_id,
    service_id,
    day: dayPlus(monday, 1),
    time: '10:30',
    capacity: 5,
  });
  await sitsDown(owner, `/calendar?view=week&day=${monday}`);
  // Before the classes are read, the arrows find only the names of the days.
  await expect(button(page, /^9:30 Key flow/)).toBeVisible();
  const grid = page.getByRole('group', { name: 'Calendar' });
  const inside = () => grid.evaluate((one) => one.contains(document.activeElement));
  for (let step = 0; step < 80 && !(await inside()); step += 1) {
    await page.keyboard.press('Tab');
  }
  await expect.poll(inside).toBe(true);
  await page.keyboard.press('Tab');
  await expect.poll(inside).toBe(false);
  for (let step = 0; step < 3 && !(await inside()); step += 1) {
    await page.keyboard.press('Shift+Tab');
  }
  await expect.poll(inside).toBe(true);
  await page.keyboard.press('ArrowDown');
  await expect(button(page, /^9:30 Key flow/)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(button(page, /^11:30 Key flow/)).toBeFocused();
  await page.keyboard.press('ArrowRight');
  const next = button(page, /^10:30 Key flow/);
  await expect(next).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 2, name: 'Key flow' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('complementary')).toHaveCount(0);
  await expect(next).toBeFocused();
});

test('something typed in the panel is not lost when Escape asks, and stays after Keep typing', async ({
  desk,
}) => {
  const { page, hands, cast, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const day = aFutureDay();
  const service_id = await makeService(owner, { name: 'Typed flow' });
  await classOn(owner, { studio_id, service_id, day, time: '10:00', capacity: 5 });
  await sitsDown(owner, `/calendar?view=day&day=${day}`);
  await hands.press(button(page, /Typed flow/));
  const panel = page.getByRole('complementary', { name: 'Typed flow' });
  await expect(panel).toBeVisible();
  const time = panel.getByLabel('Time');
  await hands.type(time, '11:30');
  await expect(time).toHaveValue('11:30');
  await page.keyboard.press('Escape');
  await expect(page.getByText('What you typed is not saved yet.')).toBeVisible();
  await hands.press(panel.getByRole('button', { name: 'Keep typing' }));
  await expect(time).toHaveValue('11:30');
  await expect(panel).toBeVisible();
});

test('who comes in the panel, and someone is checked in', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const starts = soon();
  const day = localDay(starts);
  const service_id = await makeService(owner, { name: 'Panel flow' });
  const session_id = await classOn(owner, {
    studio_id,
    service_id,
    day,
    time: localTime(starts),
    capacity: 5,
  });
  const person_id = await makeClient(owner, 'Gus');
  await book(owner, { studio_id, session_id, person_id });
  await sitsDown(await cast.hires('Fern', 'front_desk'), `/calendar?view=day&day=${day}`);
  await hands.press(button(page, /Panel flow/));
  const panel = page.getByRole('complementary', { name: 'Panel flow' });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole('link', { name: 'Who comes' })).toBeVisible();
  const guest = line(page, 'Gus');
  await expect(guest).toBeVisible();
  await hands.press(panel.getByRole('button', { name: /^Check in: Gus / }));
  await expect(panel.getByRole('button', { name: /^Not here after all: Gus / })).toBeVisible();
  await expect(guest).toContainText('Here');
  await check('the calendar panel');
});

test('a filter stays in the address, survives a reload, and the way back shows both again', async ({
  desk,
}) => {
  const { page, hands, cast, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const day = aFutureDay();
  const iris = await cast.hires('Iris', 'instructor');
  const jude = await cast.hires('Jude', 'instructor');
  const service_id = await makeService(owner, { name: 'Filter flow' });
  await owner.post('/api/v1/services/teachers/set', {
    service_id,
    person_ids: [iris.person_id, jude.person_id],
  });
  await classOn(owner, {
    studio_id,
    service_id,
    day,
    time: '09:30',
    capacity: 5,
    instructor_id: iris.person_id,
  });
  await classOn(owner, {
    studio_id,
    service_id,
    day,
    time: '10:30',
    capacity: 5,
    instructor_id: jude.person_id,
  });
  const address = `/calendar?view=day&day=${day}`;
  await sitsDown(owner, address);
  const irisClass = button(page, /^9:30 Filter flow/);
  const judeClass = button(page, /^10:30 Filter flow/);
  await expect(irisClass).toBeVisible();
  await expect(judeClass).toBeVisible();
  await hands.press(page.getByRole('button', { name: 'Filter', exact: true }));
  await hands.press(
    page.getByRole('group', { name: 'Teachers' }).getByRole('button', { name: /Iris/ }),
  );
  await expect(page).toHaveURL(new RegExp(`teacher=${iris.person_id}`));
  await expect(irisClass).toBeVisible();
  await expect(judeClass).toHaveCount(0);
  await page.reload();
  await expect(irisClass).toBeVisible();
  await expect(judeClass).toHaveCount(0);
  await page.goBack();
  await expect(irisClass).toBeVisible();
  await expect(judeClass).toBeVisible();
  await expect(page).not.toHaveURL(/teacher=/);
});

test('day by teacher puts two classes at the same time in two columns under their names', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'Only a wide screen shows the columns of teachers.');
  const { page, cast, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const day = aFutureDay();
  const nina = await cast.hires('Nina', 'instructor');
  const omar = await cast.hires('Omar', 'instructor');
  const service_id = await makeService(owner, { name: 'Column flow' });
  await owner.post('/api/v1/services/teachers/set', {
    service_id,
    person_ids: [nina.person_id, omar.person_id],
  });
  for (const instructor of [nina, omar]) {
    await classOn(owner, {
      studio_id,
      service_id,
      day,
      time: '10:00',
      capacity: 5,
      instructor_id: instructor.person_id,
    });
  }
  await sitsDown(owner, `/calendar?view=day&day=${day}`);
  const ninaColumn = page.getByRole('group', { name: /^Nina / });
  const omarColumn = page.getByRole('group', { name: /^Omar / });
  await expect(ninaColumn).toBeVisible();
  await expect(omarColumn).toBeVisible();
  const [ninaBox, omarBox] = [await boxOf(ninaColumn), await boxOf(omarColumn)];
  expect(Math.abs(ninaBox.x - omarBox.x)).toBeGreaterThan(40);
  for (const [column, given] of [
    [ninaColumn, 'Nina'],
    [omarColumn, 'Omar'],
  ] as const) {
    const session = column.getByRole('button', { name: /Column flow/ });
    await expect(session).toBeVisible();
    const head = await boxOf(page.getByText(given, { exact: true }).filter({ visible: true }));
    const box = await boxOf(session);
    const middle = head.x + head.width / 2;
    expect(head.y).toBeLessThan(box.y);
    expect(middle).toBeGreaterThan(box.x);
    expect(middle).toBeLessThan(box.x + box.width);
  }
});
