import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { ChoicesField } from '../../parts/form.tsx';
import { Note } from '../../ui/page.tsx';

type Line = Schemas['CoverageLine'];

const EVERYTHING = 'everything';
const NO_LINES: readonly Line[] = [];

const ANYTHING: Line = {
  service_id: null,
  service_tag_id: null,
  appointment_option_id: null,
  studio_id: null,
  includes_video: false,
};

/** For all sessions of one service, or for everything that has no price of its own. */
const isPlain = (line: Line): boolean =>
  line.service_tag_id == null &&
  line.appointment_option_id == null &&
  line.studio_id == null &&
  !line.includes_video;

/** What was ticked, and the finer rules that only an assistant can make, as they were. */
export function readCoverage(typed: Typed, now: readonly Line[] = NO_LINES): Line[] {
  const ticked = typed
    .all('coverage')
    .map((one) => ({ ...ANYTHING, service_id: one === EVERYTHING ? null : one }));
  return [...ticked, ...now.filter((line) => !isPlain(line))];
}

export function CoverageField({ now = NO_LINES }: { now?: readonly Line[] }) {
  const texts = useMessages().productsPage;
  const { services, nameOf } = useOffer();
  const ticked = now.filter(isPlain).map(({ service_id }) => service_id ?? EVERYTHING);
  const offered = services.filter(({ kind }) => kind !== 'rental');
  // A service that is no longer given has no box, and stays all the same.
  const gone = ticked.filter(
    (one) => one !== EVERYTHING && !offered.some(({ service_id }) => service_id === one),
  );
  const others = now.filter((line) => !isPlain(line)).length + gone.length;
  return (
    <>
      <ChoicesField
        kind="any"
        name="coverage"
        label={texts.covers}
        chosen={ticked}
        choices={[
          [EVERYTHING, texts.everything],
          ...offered.map(({ service_id }) => [service_id, nameOf(service_id)] as const),
        ]}
      />
      {gone.map((one) => (
        <input key={one} type="hidden" name="coverage" value={one} />
      ))}
      {others > 0 && <Note>{texts.otherRules(others)}</Note>}
    </>
  );
}
