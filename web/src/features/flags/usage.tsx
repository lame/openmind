import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage } from '../../i18n/context.ts';
import { CopyButton } from '../../parts/copy-button.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Opens } from '../../ui/look.tsx';
import { Words } from '../../ui/media.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import type { Place } from './steps-form.tsx';
import { useWords } from './words.ts';

const DAYS = 30;

/** How a page uses it, and whether pages still do. */
export function Usage({ place }: { place: Place }) {
  const { flag } = place;
  const { texts } = useWords(flag);
  if (!flag.for_sites) {
    return null;
  }
  return (
    <Section title={texts.onWebsite}>
      <Opens title={texts.showCode}>{() => <ForWebsite place={place} />}</Opens>
      <Opens title={texts.showUsage}>{() => <Days place={place} />}</Opens>
    </Section>
  );
}

function Days({ place: { flag, environment } }: { place: Place }) {
  const { texts, name } = useWords(flag);
  const language = useLanguage();
  const reading = useRead('/api/v1/flags/use', { key: flag.key, environment, days: DAYS });
  const number = (count: number): string => count.toLocaleString(language);
  return (
    <Shown reading={reading}>
      {({ items, last_said_on }) => {
        const shown = [...new Set(items.map(({ variation }) => variation))].map((variation) => {
          const days = items.filter((one) => one.variation === variation);
          const times = days.reduce((sum, one) => sum + one.times, 0);
          return {
            variation,
            times,
            last:
              days
                .map(({ on }) => on)
                .toSorted()
                .at(-1) ?? '',
          };
        });
        if (shown.length === 0) {
          const isSaid = typeof last_said_on === 'string';
          return (
            <p>{isSaid ? texts.notShown(dateText(last_said_on, language)) : texts.noPageSays}</p>
          );
        }
        return (
          <>
            <Table
              heads={[texts.variation, texts.shownTimes, texts.shownLast]}
              rows={shown.map(({ variation, times, last }) => ({
                id: variation,
                cells: [name(variation), number(times), dateText(last, language)],
              }))}
            />
            <Note>{texts.usageMeans}</Note>
          </>
        );
      }}
    </Shown>
  );
}

/** To paste into a page, or to give to whoever or whatever builds the website. */
function ForWebsite({ place: { flag, environment } }: { place: Place }) {
  const { texts } = useWords(flag);
  const { origin } = usePlatform();
  const { off } = flag[environment].setting;
  const today = flag.variations.find(({ key }) => key === off)?.value ?? null;
  const key = JSON.stringify(flag.key);
  const where = environment === 'live' ? '' : ", environment: 'test'";
  const code = [
    '<script type="module">',
    `  import { openFlags, rememberVisitor } from '${origin}/embed/flags-v1.js';`,
    '',
    `  // ${texts.codeVisitor}`,
    `  const flags = openFlags({ flags: [${key}], visitor: rememberVisitor()${where} });`,
    '  await flags.ready;',
    `  // ${texts.codeValue}`,
    `  const value = flags.value(${key}, ${inScript(today)});`,
    `  // ${texts.codeShown}`,
    `  flags.shown(${key});`,
    `  // ${texts.codeTrack}`,
    "  // flags.track('trial-form-sent');",
    '</script>',
  ].join('\n');
  return (
    <>
      <Note>{texts.codeMeans}</Note>
      <Words>{code}</Words>
      <CopyButton text={code} label={texts.copyCode} />
    </>
  );
}

/** A value can hold the end of a script. */
const inScript = (value: unknown): string => JSON.stringify(value).replaceAll('<', '\\u003c');
