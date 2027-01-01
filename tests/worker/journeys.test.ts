import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { agentJourney } from './journeys/agent.ts';
import { bookkeeperJourney } from './journeys/bookkeeper.ts';
import { type Cast, makeCast } from './journeys/cast.ts';
import { clientJourney } from './journeys/client.ts';
import { deskJourney } from './journeys/desk.ts';
import { instructorJourney } from './journeys/instructor.ts';
import { managerJourney } from './journeys/manager.ts';
import { marketerJourney } from './journeys/marketer.ts';
import { newStaffJourney } from './journeys/new-staff.ts';
import { ownerJourney } from './journeys/owner.ts';
import { serve } from './server.ts';

// Each role's work from the request to the database and back, in one studio (docs/design/17-journeys.md).
// It is a try-out studio: cards and mail are made up. So this does not replace the trials with real
// accounts in the finish line of docs/plan.md. Emails about bookings go out after a minute, so one
// test at the end waits for those of all journeys.
const server = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
let cast: Cast;

beforeAll(async () => {
  cast = await makeCast(server);
}, 30_000);

afterAll(() => server.close());

describe('Owner', () => {
  ownerJourney(() => cast);
});

describe('New member of staff', () => {
  newStaffJourney(() => cast);
});

describe('Front desk', () => {
  deskJourney(() => cast);
});

describe('Instructor', () => {
  instructorJourney(() => cast);
});

describe('Client', () => {
  clientJourney(() => cast);
});

describe('Manager', () => {
  managerJourney(() => cast);
});

describe('Bookkeeper', () => {
  bookkeeperJourney(() => cast);
});

describe('Marketer', () => {
  marketerJourney(() => cast);
});

describe('Agent', () => {
  agentJourney(() => cast);
});

it('sends every email that the journeys expect', async () => {
  expect(cast.mails.expected()).toBeGreaterThan(0);
  await expect
    .poll(async () => cast.mails.missing(), { timeout: 90_000, interval: 500 })
    .toEqual([]);
  expect(await cast.mails.forbidden()).toEqual([]);
}, 100_000);
