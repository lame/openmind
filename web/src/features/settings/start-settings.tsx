import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Badge, Button, Item, List, Note, Onward, Row, Section, Stack } from '../../ui/page.tsx';
import { Bookings } from './company-settings.tsx';
import { Services } from './offer-settings.tsx';
import { PrivateSettings } from './private-settings.tsx';
import { Sold } from './product-settings.tsx';
import { Locations, Rooms } from './studio-settings.tsx';

type Step = Schemas['FirstStep'];
type Part = Step['part'];

/** Parts with a page of their own. They are too much to stand here. */
const PAGES = {
  team: '/settings/team',
  timetable: '/calendar',
  rules: '/settings/rules',
  forms: '/settings/forms',
  cards: '/settings/payments',
  look: '/settings/company',
  clients: '/settings/import',
} as const satisfies Partial<Record<Part, string>>;

const Addresses = () => <EachStudio>{(place) => <Locations place={place} />}</EachStudio>;
const EachRoom = () => <EachStudio>{(place) => <Rooms place={place} />}</EachStudio>;

function Prices() {
  return (
    <Shown reading={useRead('/api/v1/products/office')}>
      {({ items, sellers }) => <Sold products={items} sellers={sellers} />}
    </Shown>
  );
}

function Opening() {
  return (
    <Shown reading={useRead('/api/v1/company')}>
      {({ merchants }) => <Bookings merchants={merchants} />}
    </Shown>
  );
}

/** What can be filled in right here. */
const HERE = {
  address: Addresses,
  rooms: EachRoom,
  services: Services,
  prices: Prices,
  private_sessions: PrivateSettings,
  opening: Opening,
} as const satisfies Partial<Record<Part, () => ReactNode>>;

/** Leads through setting up a studio, with one part open at a time. What is done, the server knows. */
export function StartSettings({
  part,
  onPart,
}: {
  part: string | undefined;
  onPart: (part: Part) => void;
}) {
  return (
    <Shown reading={useRead('/api/v1/first-steps')}>
      {({ items }) => <Guide steps={items} part={part} onPart={onPart} />}
    </Shown>
  );
}

const isNext = ({ standing, waits_for }: Step): boolean => standing === 'open' && waits_for == null;

function Guide({
  steps,
  part,
  onPart,
}: {
  steps: readonly Step[];
  part: string | undefined;
  onPart: (part: Part) => void;
}) {
  const texts = useMessages().startPage;
  // It stays when it is done, so that nobody is taken away from a second address.
  const [first] = useState(() => (steps.find(isNext) ?? steps.at(-1))?.part);
  const open = steps.find((one) => one.part === part) ?? steps.find((one) => one.part === first);
  const asked = steps.filter(({ standing }) => standing !== 'left_out');
  const done = asked.filter(({ standing }) => standing === 'done').length;
  const place = open === undefined ? -1 : steps.indexOf(open);
  const next = [...steps.slice(place + 1), ...steps.slice(0, Math.max(place, 0))].find(isNext);
  return (
    <>
      <Section title={texts.title}>
        <p>{texts.why}</p>
        <Note>{done === asked.length ? texts.allDone : texts.done(done, asked.length)}</Note>
      </Section>
      {open !== undefined && (
        <OnePart key={open.part} step={open}>
          {next !== undefined && (
            <Button
              quiet={open.standing === 'open'}
              onPress={() => {
                onPart(next.part);
              }}
            >
              {texts.next(texts.parts[next.part].name)}
            </Button>
          )}
        </OnePart>
      )}
      <Section title={texts.list}>
        <List>
          {steps.map((step) => (
            <Item key={step.part}>
              <Link
                to="/settings/start"
                search={{ part: step.part }}
                aria-current={step === open ? 'step' : undefined}
              >
                {texts.parts[step.part].name}
              </Link>{' '}
              <Badge {...(step.standing === 'done' && { look: 'good' })}>
                {texts.standings[step.standing]}
              </Badge>
            </Item>
          ))}
        </List>
      </Section>
    </>
  );
}

const isHere = (part: Part): part is keyof typeof HERE => part in HERE;
const hasPage = (part: Part): part is keyof typeof PAGES => part in PAGES;

function OnePart({ step, children }: { step: Step; children: ReactNode }) {
  const texts = useMessages().startPage;
  const { part, standing, waits_for } = step;
  const { name, why } = texts.parts[part];
  const Fields = isHere(part) ? HERE[part] : null;
  return (
    <Section title={name}>
      <Stack>
        <p>{why}</p>
        {waits_for != null && <Note urgent>{texts.waitsFor(texts.parts[waits_for].name)}</Note>}
        {Fields !== null && waits_for == null && <Fields />}
        {hasPage(part) && waits_for == null && (
          <Onward>
            <Link to={PAGES[part]}>{texts.goThere(name)}</Link>
          </Onward>
        )}
        <Row>
          {children}
          {standing !== 'done' && part !== 'opening' && (
            <ActButton
              path="/api/v1/first-steps/leave-out"
              input={{ part, left_out: standing === 'open' }}
            >
              {standing === 'open' ? texts.leaveOut : texts.takeUp}
            </ActButton>
          )}
        </Row>
      </Stack>
    </Section>
  );
}

type Place = Schemas['StudioPlaces'];

function EachStudio({ children }: { children: (place: Place) => ReactNode }) {
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const open = items.filter(({ state }) => state !== 'closed');
        return open.map((place) => (
          <div key={place.studio.studio_id}>
            {open.length > 1 && <h3>{place.studio.name}</h3>}
            {children(place)}
          </div>
        ));
      }}
    </Shown>
  );
}
