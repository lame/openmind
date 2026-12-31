import { expect, it } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import {
  aFutureDay,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  localDay,
  makeService,
  type Person,
  weekdayOf,
  withQuery,
} from './cast.ts';

interface Hub {
  readonly cast: Cast;
  readonly marketer: Person;
  readonly manager: Person;
  readonly plan_id: string;
  readonly channel_id: string;
}

interface Arrival {
  readonly campaign: string;
  readonly source: string;
  readonly medium: string;
}

interface Campaign {
  readonly campaign_id: string;
  readonly version: number;
}

interface Clients {
  readonly yes: Person;
  readonly no: Person;
}

async function openHub(cast: Cast): Promise<Hub> {
  const marketer = await cast.hires('Mara', 'marketer');
  const manager = await cast.hires('Miles', 'manager');
  const today = localDay();
  const made = await marketer.post('/api/v1/marketing/plans/create', {
    name: 'Winter workshop',
    first_day: today,
    last_day: dayPlus(today, 7),
    goal: { measure: 'bookings', target: 5 },
  });
  const plan_id = textAt(made, 'plan_id');
  const channel = await marketer.post('/api/v1/marketing/channels/create', {
    name: 'Harbour Facebook',
    network: 'facebook',
    link: 'https://www.facebook.com/example',
  });
  const channel_id = textAt(channel, 'channel_id');
  const listed = await marketer.get('/api/v1/marketing/channels');
  const found = listAt(listed, 'items').find((one) => textAt(one, 'channel_id') === channel_id);
  await marketer.post('/api/v1/marketing/channels/set-posting-times', {
    channel_id,
    version: numberAt(found, 'version'),
    posting_times: [
      { weekday: weekdayOf(dayPlus(today, 2)), time: '09:30' },
      { weekday: weekdayOf(dayPlus(today, 5)), time: '17:00' },
    ],
  });
  return { cast, marketer, manager, plan_id, channel_id };
}

async function postFilled(hub: Hub): Promise<string> {
  const created = await hub.marketer.post('/api/v1/marketing/posts/create', {
    channel_ids: [hub.channel_id],
    kind: 'text',
    body: { text: 'New winter workshop is open for booking.' },
    plan_id: hub.plan_id,
  });
  const post_id = textAt(created, 'items', 0, 'post_id');
  expect(at(created, ['items', 0, 'state'])).toBe('draft');
  expect(at(created, ['items', 0, 'problems'])).toEqual([]);
  const asked = await hub.marketer.post('/api/v1/marketing/posts/ask-approval', {
    post_id,
    version: numberAt(created, 'items', 0, 'version'),
    when: { type: 'next_free_time' },
  });
  expect(at(asked, ['state'])).toBe('waiting_approval');
  const publish_at = textAt(asked, 'publish_at');
  const refused = await hub.marketer.refused('/api/v1/marketing/posts/approve', {
    post_id,
    version: numberAt(asked, 'version'),
  });
  expect(refused).toBe('not_allowed');
  const approved = await hub.manager.post('/api/v1/marketing/posts/approve', {
    post_id,
    version: numberAt(asked, 'version'),
  });
  expect(at(approved, ['state'])).toBe('scheduled');
  expect(at(approved, ['approved_by'])).toBe(hub.manager.person_id);
  expect(at(approved, ['publish_at'])).toBe(publish_at);
  return post_id;
}

async function postIsScheduled(hub: Hub, post_id: string): Promise<void> {
  const listed = await hub.marketer.get(
    withQuery('/api/v1/marketing/posts', { plan_id: hub.plan_id }),
  );
  const found = listAt(listed, 'items').find((one) => textAt(one, 'post_id') === post_id);
  expect(at(found, ['state'])).toBe('scheduled');
}

async function linkCounts(hub: Hub): Promise<Arrival> {
  const made = await hub.marketer.post('/api/v1/marketing/links/create', {
    plan_id: hub.plan_id,
    target: 'https://www.example.com/workshops',
    source: 'instagram',
    medium: 'social',
  });
  const code = textAt(made, 'code');
  expect(textAt(made, 'link')).toBe(`${hub.cast.origin}/l/${code}`);
  const opened = await hub.cast.raw(`/l/${code}`, { redirect: 'manual' });
  expect(opened.status).toBe(302);
  const location = opened.headers.get('Location') ?? '';
  expect(location.startsWith('https://www.example.com/workshops?')).toBe(true);
  expect(location).toContain('utm_source=instagram');
  expect(location).toContain('utm_medium=social');
  expect(location).toContain('utm_campaign=winter-workshop');
  const links = await hub.marketer.get('/api/v1/marketing/links');
  const one = listAt(links, 'items').find((item) => textAt(item, 'code') === code);
  expect(at(one, ['clicks'])).toBe(1);
  const result = await hub.marketer.get(
    withQuery('/api/v1/marketing/plans/result', { plan_id: hub.plan_id }),
  );
  expect(at(result, ['all'])).toEqual({
    visits: 1,
    sign_ups: 0,
    bookings: 0,
    sales: 0,
    new_clients: 0,
  });
  const source = listAt(result, 'by_source').find((item) => textAt(item, 'source') === 'instagram');
  expect(at(source, ['counts', 'visits'])).toBe(1);
  const tag = (name: string): string => new URL(location).searchParams.get(name) ?? '';
  return { campaign: tag('utm_campaign'), source: tag('utm_source'), medium: tag('utm_medium') };
}

async function workshopFills(hub: Hub, client: Person, arrival: Arrival): Promise<void> {
  const { cast, marketer, plan_id } = hub;
  const service_id = await makeService(cast.owner, { name: 'Winter workshop' });
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: aFutureDay(),
    time: '19:00',
    capacity: 5,
  });
  await cast.owner.post('/api/v1/passes/give', {
    person_id: client.person_id,
    product_id: cast.product_id,
  });
  // The page that the link leads to says so once the client has signed in.
  await client.post('/api/v1/me/arrivals/note', arrival);
  const booked = await client.post('/api/v1/bookings/create', { session_id });
  expect(at(booked, ['state'])).toBe('booked');
  const result = await marketer.get('/api/v1/marketing/plans/result', { plan_id });
  const counts = { visits: 1, sign_ups: 1, bookings: 1, sales: 0, new_clients: 0 };
  expect(at(result, ['all'])).toEqual(counts);
  const source = listAt(result, 'by_source').find((item) => textAt(item, 'source') === 'instagram');
  expect(at(source, ['counts'])).toEqual(counts);
}

async function setPostalAddress(hub: Hub): Promise<void> {
  await hub.cast.owner.post('/api/v1/locations/create', {
    studio_id: hub.cast.studio_id,
    name: 'Harbour Street',
    address: {
      lines: ['12 Harbour Street'],
      city: 'Rockport',
      region: 'ME',
      postal_code: '04856',
      country: 'US',
    },
  });
}

async function openClients(hub: Hub): Promise<Clients> {
  const yes = await hub.cast.client('yes.marketing@example.com');
  await yes.post('/api/v1/me/update', { given_name: 'Yara', family_name: 'Yes' });
  const no = await hub.cast.client('no.marketing@example.com');
  await no.post('/api/v1/me/update', { given_name: 'Nils', family_name: 'No' });
  await yes.post('/api/v1/me/consents/set', { marketing_email: true });
  expect(at(await yes.get('/api/v1/me/consents'), ['marketing_email'])).toBe('granted');
  expect(at(await no.get('/api/v1/me/consents'), ['marketing_email'])).toBe('unknown');
  return { yes, no };
}

async function draftCampaign(hub: Hub): Promise<Campaign> {
  const made = await hub.marketer.post('/api/v1/marketing/campaigns/create', {
    studio_id: hub.cast.studio_id,
    name: 'Winter news',
    plan_id: hub.plan_id,
    audience: { of: 'company' },
    letters: {
      en: {
        subject: 'Winter workshop is open',
        text: 'Hello {name},\n\nOur winter workshop is open for booking.',
      },
    },
  });
  const campaign_id = textAt(made, 'campaign_id');
  const listed = await hub.marketer.get('/api/v1/marketing/campaigns');
  const found = listAt(listed, 'items').find((one) => textAt(one, 'campaign_id') === campaign_id);
  expect(at(found, ['state'])).toBe('draft');
  const version = numberAt(found, 'version');
  const refused = await hub.marketer.refused('/api/v1/marketing/campaigns/schedule', {
    campaign_id,
    version,
  });
  expect(refused).toBe('not_allowed');
  return { campaign_id, version };
}

async function managerSendsCampaign(hub: Hub, campaign: Campaign): Promise<void> {
  const { campaign_id } = campaign;
  const audience = await hub.manager.get('/api/v1/marketing/campaigns/audience', { campaign_id });
  expect(audience).toMatchObject({ agreed: 1, emails: 1 });
  await hub.manager.post('/api/v1/marketing/campaigns/schedule', {
    campaign_id: campaign.campaign_id,
    version: campaign.version,
  });
}

async function marketerRefusals(hub: Hub, client: Person): Promise<void> {
  const { cast, marketer } = hub;
  expect(await marketer.refused('/api/v1/people')).toBe('not_allowed');
  const day = localDay();
  const money = await marketer.refused(
    withQuery('/api/v1/money/statement', { from: day, until: day }),
  );
  expect(money).toBe('not_allowed');
  const orders = await marketer.refused(
    withQuery('/api/v1/desk/sales', { studio_id: cast.studio_id }),
  );
  expect(orders).toBe('not_allowed');
  const about = { studio_id: cast.studio_id, person_id: client.person_id };
  const notes = '/api/v1/people/notes';
  expect(at(await cast.owner.get(notes, about), ['items'])).toEqual([]);
  // For whoever has nothing to do with a client, the client is not there.
  expect(await marketer.refused(withQuery(notes, about))).toBe('not_found');
}

export function marketerJourney(cast: () => Cast): void {
  it('Marketer fills a workshop', async () => {
    const hub = await openHub(cast());
    const post_id = await postFilled(hub);
    await postIsScheduled(hub, post_id);
    const arrival = await linkCounts(hub);
    await setPostalAddress(hub);
    const clients = await openClients(hub);
    await workshopFills(hub, clients.yes, arrival);
    const campaign = await draftCampaign(hub);
    await managerSendsCampaign(hub, campaign);
    hub.cast.mails.expect(
      clients.yes.email,
      'Winter workshop is open',
      'Our winter workshop is open',
    );
    hub.cast.mails.never(clients.no.email, 'Winter workshop is open');
    await marketerRefusals(hub, clients.yes);
  });
}
