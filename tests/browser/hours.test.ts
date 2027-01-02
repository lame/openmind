import { expect, type Locator, type Page } from '@playwright/test';
import { type Cast, dayPlus, lastMonday, listAt, localDay } from '../worker/journeys/cast.ts';
import { numberAt } from '../worker/studio.ts';
import { fingerOn } from './finger.ts';
import { privately } from './furnished.ts';
import { test } from './team.ts';
import { button } from './visitor.ts';

// The free hours of a teacher in the calendar of the staff: added, moved, made longer and taken out,
// for every week or for one day, and what is hatched while a private session is planned.

const monday = dayPlus(lastMonday(localDay()), 14);
const tuesday = dayPlus(monday, 1);
const wednesday = dayPlus(monday, 2);

const words = (day: string, look: Intl.DateTimeFormatOptions): string =>
  new Intl.DateTimeFormat('en', { ...look, timeZone: 'UTC' }).format(new Date(`${day}T00:00:00Z`));
const dayName = (day: string) => words(day, { weekday: 'long', month: 'long', day: 'numeric' });
const shortName = (day: string) => words(day, { month: 'long', day: 'numeric' });

const columnOf = (page: Page, day: string): Locator =>
  page.getByRole('group', { name: dayName(day), exact: true });
const freeIn = (page: Page, day: string): Locator =>
  columnOf(page, day).getByRole('button', { name: /^Free/ });

const heard = (page: Page, text: RegExp) =>
  expect(page.getByRole('status').filter({ hasText: text })).toHaveCount(1);

interface Line {
  readonly on:
    | { readonly type: 'every'; readonly weekday: string }
    | { readonly type: 'only'; readonly day: string };
  readonly from: string;
  readonly until: string;
  readonly open: boolean;
}

const every = (weekday: string, from: string, until: string): Line => ({
  on: { type: 'every', weekday },
  from,
  until,
  open: true,
});

async function setHours({ owner, studio_id }: Cast, person_id: string, hours: readonly Line[]) {
  const whose = { studio_id, person_id };
  const version = numberAt(await owner.get('/api/v1/appointments/hours', whose), 'hours_version');
  await owner.post('/api/v1/appointments/hours/set', { ...whose, hours: [...hours], version });
}

const linesOf = async ({ owner, studio_id }: Cast, person_id: string) =>
  listAt(await owner.get('/api/v1/appointments/hours', { studio_id, person_id }), 'hours');

/** A teacher who gives private sessions, with these hours. Each test has one of its own. */
async function teacher(cast: Cast, name: string, hours: readonly Line[]) {
  const person = await cast.hires(name, 'instructor');
  await privately(cast, person.person_id, tuesday);
  await setHours(cast, person.person_id, hours);
  return person;
}

const middleOf = async (what: Locator) => {
  const box = await what.boundingBox();
  if (box === null) {
    throw new Error('It has no place on the screen');
  }
  return { ...box, midX: box.x + box.width / 2, midY: box.y + box.height / 2 };
};

const hoursAt = (person_id: string, day = tuesday) => `/calendar?day=${day}&hours=${person_id}`;

/** A button, or on a phone one of the views to pick. */
const wayToHours = (page: Page): Locator =>
  button(page, 'Hours').or(page.getByLabel('View').getByRole('option', { name: 'Hours' }));

async function toHours(page: Page): Promise<void> {
  await expect(wayToHours(page)).toHaveCount(1);
  const pick = page.getByLabel('View').and(page.locator('select'));
  await ((await pick.count()) === 1
    ? pick.selectOption({ label: 'Hours' })
    : button(page, 'Hours').click());
}

const undoLine = (page: Page, text: RegExp) =>
  expect(page.getByRole('group', { name: text })).toBeVisible();

test('a press in an empty place adds hours for every week, and the keyboard has a button for it', async ({
  desk,
  hasTouch,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { person_id } = await teacher(cast, 'Abe', [every('tuesday', '09:00', '11:00')]);
  await sitsDown(cast.owner, `/calendar?day=${tuesday}&teacher=${person_id}`);
  await toHours(page);
  await expect(page).toHaveURL(new RegExp(`hours=${person_id}`));
  const block = freeIn(page, tuesday);
  await expect(block).toHaveAccessibleName(/9:00.*11:00 AM.*every Tuesday/i);
  await page.waitForLoadState('networkidle');
  const { midX, y, height } = await middleOf(block);
  // Two hours high, so this is within the half hour from noon on.
  const at = y + (3.1 / 2) * height;
  await (hasTouch ? page.touchscreen.tap(midX, at) : page.mouse.click(midX, at));
  const panel = page.getByRole('complementary', { name: 'Add hours' });
  await expect(panel.getByLabel('From')).toHaveValue('12:00');
  await expect(panel.getByLabel('Until')).toHaveValue('14:00');
  await expect(panel.getByRole('radio', { name: 'Every Tuesday' })).toBeChecked();
  await check('adding free hours');
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(panel).toHaveCount(0);
  await expect(block).toHaveCount(2);
  await undoLine(page, /Every Tuesday, 12:00.*2:00 PM/);
  await check('free hours');
  expect(await linesOf(cast, person_id)).toHaveLength(2);
  await hands.press(button(page, 'Undo'));
  await expect(block).toHaveCount(1);
  await hands.press(button(page, 'Add hours'));
  await expect(panel.getByLabel('From')).toHaveValue('09:00');
  await hands.press(panel.getByRole('button', { name: 'Cancel' }));
  await hands.press(button(page, 'Done'));
  await expect(wayToHours(page)).toHaveCount(1);
});

test('hours move to another day and get longer with the mouse, and come back', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no mouse.');
  const { page, hands, cast, sitsDown } = desk;
  const friday = every('friday', '08:00', '10:00');
  const { person_id } = await teacher(cast, 'Bob', [every('tuesday', '09:00', '11:00'), friday]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await expect(freeIn(page, tuesday)).toBeVisible();
  await page.waitForLoadState('networkidle');
  const from = await middleOf(freeIn(page, tuesday));
  const to = await middleOf(columnOf(page, wednesday));
  await page.mouse.move(from.midX, from.midY);
  await page.mouse.down();
  await page.mouse.move(to.midX, from.midY + from.height / 2, { steps: 8 });
  await page.mouse.up();
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(
    /10:00 AM.*12:00 PM.*every Wednesday/i,
  );
  await expect(freeIn(page, tuesday)).toHaveCount(0);
  const moved = await middleOf(freeIn(page, wednesday));
  await page.mouse.move(moved.midX, moved.y + moved.height - 3);
  await page.mouse.down();
  await page.mouse.move(moved.midX, moved.y + moved.height * 1.5, { steps: 6 });
  await page.mouse.up();
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(/10:00 AM.*1:00 PM/);
  expect(await linesOf(cast, person_id)).toContainEqual(friday);
  await hands.press(button(page, 'Undo'));
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(/10:00 AM.*12:00 PM/);
  await heard(page, /Put back/);
});

test('the keys alone lift hours, move them, make them longer and put them down', async ({
  desk,
  hasTouch,
}) => {
  test.skip(hasTouch, 'A phone has no keys.');
  const { page, cast, sitsDown } = desk;
  const { person_id } = await teacher(cast, 'Cal', [every('tuesday', '09:00', '11:00')]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await freeIn(page, tuesday).focus();
  await page.keyboard.press('Space');
  await expect(button(page, 'Put it here')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+ArrowDown');
  await page.keyboard.press('ArrowRight');
  await heard(page, /9:15.*11:30/);
  await page.keyboard.press('Enter');
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(/9:15.*11:30 AM/);
  await expect(freeIn(page, wednesday)).toBeFocused();
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Escape');
  await expect(freeIn(page, wednesday)).toBeFocused();
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(/9:15/);
});

test('whoever cannot pull moves hours with buttons', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { person_id } = await teacher(cast, 'Dan', [every('tuesday', '09:00', '11:00')]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await hands.press(freeIn(page, tuesday));
  const panel = page.getByRole('complementary');
  await hands.press(panel.getByRole('button', { name: 'Move', exact: true }));
  await hands.press(page.getByRole('button', { name: 'Later', exact: true }));
  await hands.press(button(page, 'Longer'));
  await hands.press(button(page, 'Right'));
  await check('moving free hours');
  await hands.press(button(page, 'Put it here'));
  await expect(freeIn(page, wednesday)).toHaveAccessibleName(/9:15.*11:30 AM/);
});

test('a finger that stays lifts hours', async ({ desk, hasTouch, browserName }) => {
  test.skip(!hasTouch || browserName !== 'chromium', 'Only Chromium takes a finger from a test.');
  const { page, cast, sitsDown } = desk;
  const { person_id } = await teacher(cast, 'Eli', [every('tuesday', '09:00', '11:00')]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await expect(freeIn(page, tuesday)).toBeVisible();
  await page.waitForLoadState('networkidle');
  const { midX, midY, height } = await middleOf(freeIn(page, tuesday));
  const finger = await fingerOn(page);
  await finger.down(midX, midY);
  await page.waitForTimeout(450);
  await finger.slide(midX, midY, midY + height / 2);
  await finger.up();
  await expect(freeIn(page, tuesday)).toHaveAccessibleName(/10:00 AM.*12:00 PM/);
});

test('one day can differ: taken out, and with hours of its own', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const weekly = every('tuesday', '09:00', '11:00');
  const { person_id } = await teacher(cast, 'Vic', [weekly]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await hands.press(freeIn(page, tuesday));
  const panel = page.getByRole('complementary');
  await hands.press(panel.getByRole('radio', { name: `Only ${shortName(tuesday)}` }));
  await hands.press(panel.getByRole('button', { name: 'Not free then' }));
  await expect(freeIn(page, tuesday)).toHaveCount(0);
  await undoLine(page, /is not free/);
  await sitsDown(cast.owner, hoursAt(person_id, dayPlus(tuesday, 7)));
  await expect(freeIn(page, dayPlus(tuesday, 7))).toHaveAccessibleName(/every Tuesday/i);
  await sitsDown(cast.owner, hoursAt(person_id));
  await expect(columnOf(page, tuesday)).toBeVisible();
  await hands.press(button(page, 'Add hours'));
  await panel.getByLabel('From').fill('14:00');
  await panel.getByLabel('Until').fill('16:00');
  await hands.press(panel.getByRole('radio', { name: /^Only/ }));
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(page.getByRole('button', { name: /^Free.*2:00.*4:00 PM.*only/i })).toBeVisible();
  await check('hours of a single day');
  expect(await linesOf(cast, person_id)).toContainEqual(weekly);
});

test('when someone else changed the hours meanwhile, it says so and loses nothing', async ({
  desk,
}) => {
  const { page, hands, cast, sitsDown } = desk;
  const own = every('tuesday', '09:00', '11:00');
  const other = every('friday', '13:00', '15:00');
  const { person_id } = await teacher(cast, 'Gus', [own]);
  await sitsDown(cast.owner, hoursAt(person_id));
  await hands.press(freeIn(page, tuesday));
  const panel = page.getByRole('complementary');
  await panel.getByLabel('Until').fill('12:00');
  await setHours(cast, person_id, [own, other]);
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(page.getByRole('alert')).toContainText('Someone else changed these hours');
  await expect(panel.getByLabel('Until')).toHaveValue('12:00');
  await hands.press(panel.getByRole('button', { name: 'Save' }));
  await expect(panel).toHaveCount(0);
  const lines = await linesOf(cast, person_id);
  expect(lines).toHaveLength(2);
  expect(lines).toContainEqual(other);
  expect(lines).toContainEqual(every('tuesday', '09:00', '12:00'));
});

test('an instructor sets only their own hours, and the front desk none', async ({ desk }) => {
  const { page, hands, cast, sitsDown } = desk;
  const hal = await teacher(cast, 'Hal', [every('tuesday', '09:00', '11:00')]);
  const ike = await teacher(cast, 'Ike', [every('tuesday', '09:00', '11:00')]);
  await sitsDown(hal, `/calendar?day=${tuesday}`);
  await toHours(page);
  await expect(page).toHaveURL(new RegExp(`hours=${hal.person_id}`));
  await expect(page.getByLabel('Hours of')).toHaveCount(0);
  await hands.press(freeIn(page, tuesday));
  await hands.press(page.getByRole('complementary').getByRole('button', { name: 'Not free then' }));
  await expect(freeIn(page, tuesday)).toHaveCount(0);
  await sitsDown(hal, hoursAt(ike.person_id));
  await expect(wayToHours(page)).toHaveCount(1);
  await sitsDown(await cast.hires('Lux', 'front_desk'), hoursAt(ike.person_id));
  await expect(page.getByRole('heading', { level: 2 })).toBeVisible();
  await page.waitForLoadState('networkidle');
  await expect(wayToHours(page)).toHaveCount(0);
});

test('while a private session is planned, the time its teacher is not free is hatched', async ({
  desk,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { person_id } = await teacher(cast, 'Kit', [every('tuesday', '09:00', '17:00')]);
  await sitsDown(cast.owner, `/calendar?view=week&day=${tuesday}&teacher=${person_id}`);
  const hatched = columnOf(page, tuesday).locator('[data-not-free]');
  await hands.press(button(page, 'Plan a class'));
  await expect(hatched).toHaveCount(0);
  const panel = page.getByRole('complementary', { name: 'Plan a class' });
  await panel.getByLabel('What').selectOption({ label: 'Alone, 60 minutes' });
  await expect(hatched).not.toHaveCount(0);
  await check('planning with hatched hours');
});
