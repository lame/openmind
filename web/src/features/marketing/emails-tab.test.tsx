// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { film, hub, mats } from '../../testing/harbour-posts.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, LOST, NEVER, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const list = '/api/v1/marketing/campaigns';
const at = (step: string) => `${list}/${step}`;
const nobody = { waiting: 0, sent: 0, skipped: 0, failed: 0 };

const everyone: Schemas['CampaignInfo']['audience'] = {
  of: 'studio',
  tag_ids: [],
  without_tag_ids: [],
  service_ids: [],
  visited_within_days: null,
  away_for_days: null,
  first_visit_within_days: null,
  min_visits: null,
  max_visits: null,
  pass_ends_within_days: null,
  max_visits_left: null,
  holds: null,
};
const draft: Schemas['CampaignInfo'] = {
  campaign_id: 'cmp_1',
  studio_id: bay.studio.studio_id,
  plan_id: null,
  name: 'Spring',
  audience: { ...everyone, visited_within_days: 90 },
  letters: { en: { subject: 'Spring is here', text: 'Hi {name}' } },
  pictures: [],
  state: 'draft',
  send_at: null,
  author_id: 'per_1',
  approved_by: null,
  people: nobody,
  version: 4,
};
const reach = { people: 40, agreed: 12, emails: 11 };

const shelf: Schemas['MediaInfo'] = {
  ...mats,
  media_id: 'med_2',
  title: 'Shelf',
  alt_text: 'A shelf of blocks',
  people: 'agreed',
};
const huge: Schemas['MediaInfo'] = { ...mats, media_id: 'med_3', title: 'Huge', fits_email: false };
const blank: Schemas['MediaInfo'] = { ...mats, media_id: 'med_4', title: 'Blank', alt_text: '' };
const unasked: Schemas['MediaInfo'] = {
  ...mats,
  media_id: 'med_5',
  title: 'Unasked',
  alt_text: 'Someone',
  people: 'not_asked_yet',
};
const six: Schemas['MediaInfo'][] = ['One', 'Two', 'Three', 'Four', 'Five', 'Six'].map(
  (title, at) => ({
    ...mats,
    media_id: `med_${at + 1}`,
    title,
    alt_text: `${title} picture`,
  }),
);

const show = (
  emails: readonly Schemas['CampaignInfo'][],
  answers = {},
  { can_send = true, language = 'en' as const } = {},
) =>
  open(
    '/marketing/emails',
    {
      ...hub([]),
      '/api/v1/tags': { items: [{ tag_id: 'tag_1', name: 'Regulars', color: null, version: 1 }] },
      [list]: { items: emails, can_send },
      [at('audience')]: reach,
      ...answers,
    },
    { language },
  );

const makes = (permission: Schemas['Permission'], studio_id?: string) => ({
  '/api/v1/me': { ...ana, permissions: [{ permission, ...(studio_id && { studio_id }) }] },
});

it('says how far an email has come', async () => {
  show([
    {
      ...draft,
      state: 'sending',
      send_at: '2027-01-07T15:00:00Z',
      people: { waiting: 5, sent: 20, skipped: 1, failed: 2 },
    },
  ]);
  const facts = await screen.findByText(/^Going out/);
  expect(facts.textContent).toBe(
    `Going out · ${bay.studio.name} · Thursday, January 7, 10:00 AM · Sent to 20 · 5 still to go · 1 left out · 2 did not work`,
  );
  expect(screen.queryByRole('button', { name: 'Change: Spring' })).toBeNull();
});

it('writes an email in both languages for a group', async () => {
  const sent = show([], { [at('create')]: { campaign_id: 'cmp_2' } });
  await press('Write an email');
  await type('Name', 'Spring');
  await type('Subject · English', 'Spring is here');
  await type('Text · English', 'Hi {name}');
  await type('Subject · Spanish', 'Llegó la primavera');
  await press('Save');
  // One half of the second language is missing, and nothing goes out half empty.
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Text · Spanish', 'Hola {name}');
  const [only] = screen.getAllByLabelText('Regulars');
  fireEvent.click(only ?? document.body);
  await type('Only who has not come for days', '60');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id: bay.studio.studio_id,
      name: 'Spring',
      plan_id: null,
      audience: { ...everyone, tag_ids: ['tag_1'], away_for_days: 60 },
      letters: {
        en: { subject: 'Spring is here', text: 'Hi {name}' },
        es: { subject: 'Llegó la primavera', text: 'Hola {name}' },
      },
      pictures: [],
    });
  });
});

it('asks for more about who gets it, and says all of it to whoever approves', async () => {
  const sent = show([draft], { [at('change')]: {} });
  await press('Change: Spring');
  const field = 'Their last pass ends in the next days';
  expect(screen.getByLabelText(field).closest('details')?.open).toBe(false);
  await type(field, '7');
  await type('Has at most so many visits left', '1');
  fireEvent.change(screen.getByLabelText('What they have now'), { target: { value: 'pass' } });
  const [, never] = screen.getAllByLabelText('Regulars');
  fireEvent.click(never ?? document.body);
  await press('Save');
  const audience = {
    ...draft.audience,
    without_tag_ids: ['tag_1'],
    pass_ends_within_days: 7,
    max_visits_left: 1,
    holds: 'pass' as const,
  };
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ audience });
  });
  cleanup();
  show([{ ...draft, audience }]);
  await press('Look at it: Spring');
  const said =
    'Who has booked at this studio · without these tags: Regulars · came in the last 90 days · last pass ends within 7 days · has 1 visit left · With a pass, and no membership';
  expect(await screen.findByText(said)).toBeTruthy();
  cleanup();
  show([{ ...draft, audience }]);
  await press('Change: Spring');
  expect(screen.getByLabelText(field).closest('details')?.open).toBe(true);
});

it('keeps a tag that the writer cannot see, and refuses days that are none', async () => {
  const hidden = { ...draft, audience: { ...draft.audience, tag_ids: ['tag_9'] } };
  const sent = show([hidden], { [at('change')]: {}, '/api/v1/tags': refused('not_allowed') });
  await press('Change: Spring');
  const kept = await screen.findByLabelText<HTMLInputElement>(/that you cannot see/);
  expect(kept.checked).toBe(true);
  await type('Only who came in the last days', '-3');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('Only who came in the last days', '30');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      campaign_id: 'cmp_1',
      version: 4,
      audience: { tag_ids: ['tag_9'], visited_within_days: 30 },
    });
  });
});

it('keeps a class that is no longer offered, and shows a mistake that is out of sight', async () => {
  const gone = { ...draft, audience: { ...draft.audience, service_ids: ['svc_9'] } };
  const sent = show([gone], { [at('change')]: {} });
  await press('Change: Spring');
  const field = 'Has at most so many visits left';
  await type(field, '70000');
  const more = screen.getByLabelText(field).closest('details');
  more?.removeAttribute('open');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(more?.open).toBe(true);
  expect(sent).toEqual([]);
  await type(field, '7');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ audience: { service_ids: ['svc_9'] } });
  });
});

it('says in one piece who did not come to something', async () => {
  const audience = { ...draft.audience, service_ids: ['svc_9'], max_visits: 0 };
  show([{ ...draft, audience }]);
  await press('Look at it: Spring');
  const said =
    'Who has booked at this studio · did not come to Something no longer offered in the last 90 days';
  expect(await screen.findByText(said)).toBeTruthy();
});

it('says how many would get it before someone approves it', async () => {
  const sent = show([draft], { [at('schedule')]: [refused('no_postal_address'), {}] });
  await press('Approve and send: Spring');
  expect(await screen.findByText(/group: 40\. .*email: 12\. .*go out now: 11\./)).toBeTruthy();
  await press('Approve and send');
  expect(await screen.findByText(/Add the address of the studio first/)).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ campaign_id: 'cmp_1', version: 4, send_at: null });
  await type('When', 'at');
  await type('Day', '2027-01-08');
  await type('Time', '09:00');
  await press('Approve and send');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ send_at: '2027-01-08T14:00:00.000Z' });
  });
});

it.each([
  ['the number', { [at('audience')]: NEVER }],
  ['the pictures', { '/api/v1/marketing/media': NEVER }],
])('offers to send only once %s came, so that the button stays', async (_, answers) => {
  show([{ ...draft, pictures: ['med_4'] }], answers);
  await press('Approve and send: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  await new Promise((done) => setTimeout(done, 50));
  expect(dialog.queryByRole('button', { name: 'Approve and send' })).toBeNull();
  expect(dialog.getByRole('button', { name: 'Cancel' })).toBeTruthy();
});

it('takes the keyboard along, and can send also when the number cannot be told', async () => {
  show([draft], { [at('audience')]: refused('not_allowed') });
  await press('Approve and send: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  expect(await dialog.findByRole('button', { name: 'Approve and send' })).toBeTruthy();
  await waitFor(() => {
    expect(document.activeElement).toBe(dialog.getByLabelText('When'));
  });
});

it('moves one that was approved, says that a change ends that, and cancels it', async () => {
  const approved: Schemas['CampaignInfo'] = {
    ...draft,
    state: 'scheduled',
    send_at: '2027-01-07T15:00:00Z',
  };
  const answers = {
    [at('schedule')]: {},
    [at('cancel')]: {},
    [at('audience')]: { ...reach, emails: 0 },
  };
  const sent = show([approved], answers);
  await press('Change: Spring');
  expect(await screen.findByText(/needs a new approval/)).toBeTruthy();
  await press('Cancel');
  await press('Send at another time: Spring');
  expect(await screen.findByText('Nobody would get it now.')).toBeTruthy();
  await press('Send at another time');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ send_at: '2027-01-07T15:00:00.000Z' });
  });
  await press('Cancel it: Spring');
  await pressLast('Cancel it');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: at('cancel'), input: { version: 4 } });
  });
});

it('says when no email service is there, and then offers no sending', async () => {
  show([draft], {}, { can_send: false });
  expect(await screen.findByText(/cannot|not sent yet/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve and send: Spring' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Send me a test: Spring' })).toBeNull();
});

it('offers a test only to whoever may change the email', async () => {
  const all = { ...draft, audience: { ...draft.audience, of: 'company' as const } };
  show([all], makes('marketing.edit', bay.studio.studio_id));
  expect(await screen.findByRole('button', { name: 'Look at it: Spring' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Send me a test: Spring' })).toBeNull();
});

it('picks pictures in the order they were picked, and leaves out clips and large ones', async () => {
  const sent = show([draft], {
    [at('change')]: {},
    '/api/v1/marketing/media': { items: [mats, shelf, film, huge] },
  });
  await press('Change: Spring');
  expect(await screen.findByText(/Some pictures are not here/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Stretching' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Huge' })).toBeNull();
  await press('Shelf');
  await press('Mats');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ pictures: ['med_2', 'med_1'] });
  });
});

it('takes no more than five pictures, and says so', async () => {
  const sent = show([draft], {
    [at('change')]: {},
    '/api/v1/marketing/media': { items: six },
  });
  await press('Change: Spring');
  for (const title of ['One', 'Two', 'Three', 'Four', 'Five']) {
    await press(title);
  }
  expect(await screen.findByText('An email can show up to 5.')).toBeTruthy();
  await press('Six');
  expect(screen.getByRole('button', { name: 'Six' })).toBeTruthy();
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      pictures: ['med_1', 'med_2', 'med_3', 'med_4', 'med_5'],
    });
  });
});

it('keeps the pictures an email has when a change is saved before the media are known', async () => {
  const sent = show([{ ...draft, pictures: ['med_2', 'med_1'] }], {
    [at('change')]: {},
    '/api/v1/marketing/media': LOST,
  });
  await press('Change: Spring');
  await type('Name', 'Spring again');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      name: 'Spring again',
      pictures: ['med_2', 'med_1'],
    });
  });
});

it('does not send while a picture has no description or its people were not asked', async () => {
  const sent = show([{ ...draft, pictures: ['med_4', 'med_5'] }], {
    [at('schedule')]: {},
    '/api/v1/marketing/media': { items: [blank, unasked] },
  });
  await press('Approve and send: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  expect(
    await dialog.findByText('“Blank” has no description yet. Write one under Pictures and videos.'),
  ).toBeTruthy();
  expect(
    dialog.getByText(
      'Nobody said yet whether the people in “Unasked” agreed to be shown. Say so under Pictures and videos.',
    ),
  ).toBeTruthy();
  expect(dialog.queryByRole('button', { name: 'Approve and send' })).toBeNull();
  expect(dialog.getByRole('button', { name: 'Cancel' })).toBeTruthy();
  expect(sent).toEqual([]);
});

it('notes what a picture lacks while writing, and still saves', async () => {
  const sent = show([{ ...draft, pictures: ['med_4'] }], {
    [at('change')]: {},
    '/api/v1/marketing/media': { items: [blank] },
  });
  await press('Change: Spring');
  expect(
    await screen.findByText('“Blank” has no description yet. Write one under Pictures and videos.'),
  ).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ pictures: ['med_4'] });
  });
});

it('shows the first picture above the text and the second below, leaving out a removed one', async () => {
  show([{ ...draft, pictures: ['med_1', 'med_gone', 'med_2'] }], {
    '/api/v1/marketing/media': { items: [mats, shelf] },
  });
  await press('Look at it: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  const text = dialog.getByText('Hi {name}');
  const first = await dialog.findByRole('img', { name: 'Twelve mats' });
  const second = await dialog.findByRole('img', { name: 'A shelf of blocks' });
  expect(first.compareDocumentPosition(text) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  expect(text.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  expect(dialog.getAllByRole('img')).toHaveLength(2);
});

it('sends a test in the language picked, with the address and a warning', async () => {
  const both = {
    ...draft,
    letters: {
      ...draft.letters,
      es: { subject: 'Llegó la primavera', text: 'Hola {name}' },
    },
  };
  const sent = show([both], {
    [at('test')]: { address: 'ana@example.com', comes_back: true },
  });
  await press('Send me a test: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  expect(
    await dialog.findByText(
      'You get it at your own email address, and nobody else does. It is sent as it was last saved.',
    ),
  ).toBeTruthy();
  await type('Language', 'es');
  await press('Send me a test');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ campaign_id: 'cmp_1', language: 'es' });
  });
  expect(
    await screen.findByText('On its way to ana@example.com. It can take a minute.'),
  ).toBeTruthy();
  expect(screen.getByRole('alert').textContent).toBe(
    'Emails to this address came back before, so it may not arrive.',
  );
  expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Send another' })).toBeTruthy();
  await press('Send another');
  expect(await screen.findByText(/You get it at your own email address/)).toBeTruthy();
});

it('sends the only language of an email without asking which', async () => {
  const sent = show([draft], {
    [at('test')]: { address: 'ana@example.com', comes_back: false },
  });
  await press('Send me a test: Spring');
  expect(screen.queryByLabelText('Language')).toBeNull();
  await press('Send me a test');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ campaign_id: 'cmp_1', language: 'en' });
  });
  expect(screen.queryByRole('alert')).toBeNull();
});

it('lets someone of one studio only look at an email to every client', async () => {
  const all = { ...draft, audience: { ...draft.audience, of: 'company' as const } };
  show([all], makes('marketing.edit', bay.studio.studio_id));
  await press('Look at it: Spring');
  const dialog = within(await screen.findByRole('dialog'));
  expect(dialog.getByText('Hi {name}')).toBeTruthy();
  expect(dialog.queryByText(/go out now/)).toBeNull();
  expect(screen.queryByRole('button', { name: 'Change: Spring' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Send me a test: Spring' })).toBeNull();
  await press('Close');
  await press('Write an email');
  const ofs = within(await screen.findByLabelText('Who is it for?')).getAllByRole('option');
  expect(ofs.map(({ textContent }) => textContent)).toEqual(['Who has booked at this studio']);
});

it('says who sends a draft to whoever may only write it', async () => {
  const words = 'Somebody who may send it does the rest, such as the owner.';
  const permissions = [{ permission: 'marketing.edit' as const }];
  show([draft], { '/api/v1/me': { ...ana, permissions } });
  expect(await screen.findByText(words)).toBeTruthy();
  cleanup();
  show([draft]);
  expect(await screen.findByText('Spring')).toBeTruthy();
  expect(screen.queryByText(words)).toBeNull();
});
