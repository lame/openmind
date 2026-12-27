import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Input } from '../../ui/field.tsx';
import { Alert, Badge, Facts, Item, List, Note, Row, Stack } from '../../ui/page.tsx';
import { ClauseFields, NEW_CLAUSE } from './clause-fields.tsx';
import { Repeated } from './repeated.tsx';
import { ServeFields } from './serve-fields.tsx';
import { type FlagStep, type Place, StepsForm } from './steps-form.tsx';
import { type Flag, readClauses, readServe, type Serve, wasSet } from './values.ts';
import { choicesOf, clauseText, useWords } from './words.ts';

type Setting = Schemas['Setting'];
type Rule = Schemas['Rule'];

/** What it decides, in words: for now, and for an earlier one in the history. */
export function SettingWords({
  flag,
  setting,
  says,
}: {
  flag: Flag;
  setting: Setting;
  says?: 'now' | 'steps';
}) {
  const { texts, name, serveText } = useWords(flag, says);
  const { is_on, off, needs, chosen, rules, otherwise } = setting;
  return (
    <Lines
      lines={[
        [texts.state, is_on ? texts.on : texts.off],
        [texts.proposed.fields.off, name(off)],
        ...(needs.length === 0
          ? []
          : [
              [
                texts.proposed.fields.needs,
                needs.map(({ flag: key, variation }) => `${key} = ${variation}`).join(', '),
              ] as const,
            ]),
        ...(chosen.length === 0 ? [] : [[texts.named, texts.howMany(chosen.length)] as const]),
        ...rules.map((rule) => [ruleText(rule, texts), serveText(rule.serve)] as const),
        [texts.proposed.fields.otherwise, serveText(otherwise)],
      ]}
    />
  );
}

/** A rule can have a long name, which would leave no room beside it on a phone. */
function Lines({ lines }: { lines: readonly (readonly [name: string, value: string])[] }) {
  return (
    <List>
      {lines.map(([name, value]) => (
        <Item key={name}>
          <strong>{name}</strong>
          <p>{value}</p>
        </Item>
      ))}
    </List>
  );
}

const ruleText = (rule: Rule, texts: ReturnType<typeof useWords>['texts']): string => {
  const asks = rule.all.map((clause) => clauseText(clause, texts)).join(texts.and);
  return [rule.name, asks || texts.always].filter(Boolean).join(': ');
};

/** What a flag decides in one environment, and everything that can be changed about it. */
export function SettingPart({ place }: { place: Place }) {
  const { flag, environment } = place;
  const texts = useMessages().flagsPage;
  const { setting } = flag[environment];
  const mayChange = can(useMe(), 'marketing.edit');
  return (
    <Stack>
      <p>
        <Badge {...(setting.is_on && { look: 'good' })}>
          {setting.is_on ? texts.on : texts.off}
        </Badge>
      </p>
      {!wasSet(flag[environment]) && <Note>{texts.neverSet}</Note>}
      {environment === 'live' && flag.two_people && <Note>{texts.twoPeople}</Note>}
      <Everyone place={place} mayChange={mayChange} />
      <Rules place={place} mayChange={mayChange} />
      <Named place={place} mayChange={mayChange} />
      {mayChange && <More place={place} />}
    </Stack>
  );
}

interface Opened {
  readonly place: Place;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

/** A button for a change that has nothing more to ask. */
function Simple({
  place,
  label,
  said,
  explains,
  step,
  isOff,
  isWhole,
}: {
  place: Place;
  label: string;
  said?: string;
  explains: string;
  step: FlagStep;
  isOff?: boolean;
  isWhole?: boolean;
}) {
  return (
    <OpenForm label={label} {...(said !== undefined && { said })}>
      {(close, cancel) => (
        <StepsForm
          place={place}
          steps={() => [step]}
          submit={label}
          {...(isOff === true && { isOff })}
          {...(isWhole === true && { isWhole })}
          close={close}
          cancel={cancel}
        >
          <p>{explains}</p>
        </StepsForm>
      )}
    </OpenForm>
  );
}

const hasGradual = ({ rules, otherwise }: Setting): boolean =>
  [otherwise, ...rules.map(({ serve }) => serve)].some(({ type }) => type === 'gradual');

function Everyone({ place, mayChange }: { place: Place; mayChange: boolean }) {
  const { flag, environment } = place;
  const { texts, name, serveText } = useWords(flag);
  const { setting } = flag[environment];
  const { kinds, fields } = texts.proposed;
  return (
    <Stack>
      <Facts
        facts={[
          [fields.off, name(setting.off)],
          ...setting.needs.map(
            ({ flag: key, variation }) => [fields.needs, `${key} = ${variation}`] as const,
          ),
        ]}
      />
      {mayChange && (
        <Row>
          {setting.is_on ? (
            <Simple
              place={place}
              label={kinds.turn_off}
              explains={texts.turnsOff(name(setting.off))}
              step={{ type: 'turn_off' }}
              isOff
            />
          ) : (
            <Simple
              place={place}
              label={kinds.turn_on}
              explains={[
                texts.turnsOn(serveText(setting.otherwise)),
                hasGradual(setting) ? texts.byTheClock : '',
              ].join(' ')}
              step={{ type: 'turn_on' }}
            />
          )}
        </Row>
      )}
    </Stack>
  );
}

const ruleId = (): string => `r-${crypto.randomUUID().slice(0, 8)}`;

function readRule(typed: Typed, rule: Rule | undefined, at: string): Rule {
  return {
    id: rule?.id ?? ruleId(),
    name: typed.text('name'),
    all: readClauses(typed),
    serve: readServe(typed, rule?.serve, at),
  };
}

function RuleForm({ rule, place, close, cancel }: Opened & { rule?: Rule }) {
  const texts = useMessages().flagsPage;
  return (
    <StepsForm
      place={place}
      steps={(typed, at) => {
        const read = readRule(typed, rule, at);
        return rule === undefined
          ? [{ type: 'add_rule', rule: read, place: null }]
          : [{ type: 'change_rule', rule: read }];
      }}
      close={close}
      cancel={cancel}
    >
      <TextField name="name" label={texts.ruleName} value={rule?.name} />
      <ClauseFields clauses={rule?.all ?? [NEW_CLAUSE]} />
      <ServeFields flag={place.flag} serve={rule?.serve} />
    </StepsForm>
  );
}

function Rules({ place, mayChange }: { place: Place; mayChange: boolean }) {
  const { flag, environment } = place;
  const { texts, serveText } = useWords(flag);
  const { rules, otherwise } = flag[environment].setting;
  const { kinds, fields } = texts.proposed;
  return (
    <div>
      <h3>{texts.whoGets}</h3>
      <Note>{texts.rulesMean}</Note>
      <List>
        {rules.map((rule, at) => (
          <Item
            key={rule.id}
            actions={mayChange && <RuleActions place={place} rule={rule} at={at} />}
          >
            <strong>{ruleText(rule, texts)}</strong>
            <p>{serveText(rule.serve)}</p>
          </Item>
        ))}
        <Item
          actions={
            mayChange && (
              <>
                <OpenForm label={texts.change} said={`${texts.change}: ${fields.otherwise}`}>
                  {(close, cancel) => (
                    <StepsForm
                      place={place}
                      steps={(typed, moment) => [
                        {
                          type: 'set_otherwise',
                          serve: readServe(typed, otherwise, moment),
                        },
                      ]}
                      close={close}
                      cancel={cancel}
                    >
                      <ServeFields flag={flag} serve={otherwise} />
                    </StepsForm>
                  )}
                </OpenForm>
                <GradualActions place={place} serve={otherwise} name={fields.otherwise} />
              </>
            )
          }
        >
          <strong>{fields.otherwise}</strong>
          <p>{serveText(otherwise)}</p>
        </Item>
      </List>
      {mayChange && (
        <Row>
          <OpenForm label={kinds.add_rule}>
            {(close, cancel) => <RuleForm place={place} close={close} cancel={cancel} />}
          </OpenForm>
        </Row>
      )}
    </div>
  );
}

function RuleActions({ place, rule, at }: { place: Place; rule: Rule; at: number }) {
  const texts = useMessages().flagsPage;
  const name = rule.name || texts.rule(at + 1);
  return (
    <>
      <OpenForm label={texts.change} said={`${texts.change}: ${name}`}>
        {(close, cancel) => <RuleForm place={place} rule={rule} close={close} cancel={cancel} />}
      </OpenForm>
      <GradualActions place={place} serve={rule.serve} name={name} rule_id={rule.id} />
      {at > 0 && (
        <Simple
          place={place}
          label={texts.moveUp}
          said={`${texts.moveUp}: ${name}`}
          explains={texts.movesUp}
          step={{ type: 'move_rule', rule_id: rule.id, place: at - 1 }}
        />
      )}
      <Simple
        place={place}
        label={texts.remove}
        said={`${texts.remove}: ${name}`}
        explains={texts.removesRule}
        step={{ type: 'remove_rule', rule_id: rule.id }}
      />
    </>
  );
}

/** Going back, standing still and going on, where a change is under way. */
function GradualActions({
  place,
  serve,
  name,
  rule_id = null,
}: {
  place: Place;
  serve: Serve;
  name: string;
  rule_id?: string | null;
}) {
  const texts = useMessages().flagsPage;
  if (serve.type !== 'gradual') {
    return null;
  }
  const stands = (serve.held_at ?? null) !== null;
  const steps = ['go_back', stands ? 'go_on' : 'hold'] as const;
  return steps.map((type) => (
    <Simple
      key={type}
      place={place}
      label={texts.gradually[type]}
      said={`${texts.gradually[type]}: ${name}`}
      explains={texts.proposed.kinds[type]}
      step={{ type, rule_id }}
    />
  ));
}

function Named({ place, mayChange }: { place: Place; mayChange: boolean }) {
  const { flag, environment } = place;
  const { texts, name, moment } = useWords(flag);
  const { chosen } = flag[environment].setting;
  const { kinds, fields } = texts.proposed;
  if (chosen.length === 0) {
    return null;
  }
  return (
    <div>
      <h3>{texts.named}</h3>
      <List>
        {chosen.map(({ kind, key, variation, until }) => (
          <Item
            key={`${kind} ${key}`}
            actions={
              mayChange && (
                <Simple
                  place={place}
                  label={texts.remove}
                  said={`${texts.remove}: ${key}`}
                  explains={kinds.unchoose}
                  step={{ type: 'unchoose', kind, key }}
                />
              )
            }
          >
            {`${kind} ${key}: ${name(variation)}`}
            {typeof until === 'string' && <Note>{`${fields.until} ${moment(until)}`}</Note>}
          </Item>
        ))}
      </List>
    </div>
  );
}

/** What is changed less often. */
function More({ place }: { place: Place }) {
  const { flag, environment } = place;
  const texts = useMessages().flagsPage;
  const { kinds } = texts.proposed;
  const other = environment === 'live' ? 'test' : 'live';
  return (
    <Row>
      <OpenForm label={texts.nameSomeone} title={kinds.choose}>
        {(close, cancel) => <ChooseForm place={place} close={close} cancel={cancel} />}
      </OpenForm>
      <OpenForm label={texts.changeOff} title={kinds.set_off}>
        {(close, cancel) => (
          <StepsForm
            place={place}
            steps={(typed) => [{ type: 'set_off', variation: typed.text('variation') }]}
            close={close}
            cancel={cancel}
          >
            <SelectField
              name="variation"
              label={texts.variation}
              value={flag[environment].setting.off}
              choices={choicesOf(flag)}
            />
          </StepsForm>
        )}
      </OpenForm>
      <OpenForm label={texts.needsButton} title={kinds.set_needs}>
        {(close, cancel) => <NeedsForm place={place} close={close} cancel={cancel} />}
      </OpenForm>
      <Simple
        place={place}
        label={kinds.draw_again}
        explains={texts.drawsAgain}
        step={{ type: 'draw_again' }}
      />
      {wasSet(flag[other]) && (
        <Simple
          place={place}
          label={texts.copyFrom[other]}
          explains={`${texts.copies} ${texts.beginsAnew}`}
          step={{ type: 'replace', setting: flag[other].setting }}
          isWhole
        />
      )}
    </Row>
  );
}

function ChooseForm({ place, close, cancel }: Opened) {
  const texts = useMessages().flagsPage;
  return (
    <StepsForm
      place={place}
      steps={(typed) => [
        {
          type: 'choose',
          chosen: {
            kind: typed.text('kind'),
            key: typed.text('key'),
            variation: typed.text('variation'),
            until: null,
          },
        },
      ]}
      close={close}
      cancel={cancel}
    >
      <TextField
        name="kind"
        label={texts.kind}
        value="visitor"
        suggestions={['visitor', 'person']}
      />
      <TextField name="key" label={texts.whoKey} hint={texts.whoKeyHint} />
      <SelectField name="variation" label={texts.variation} choices={choicesOf(place.flag)} />
    </StepsForm>
  );
}

function NeedsForm({ place, close, cancel }: Opened) {
  const { flag, environment } = place;
  const texts = useMessages().flagsPage;
  const { needs } = flag[environment].setting;
  const { outcome } = useRead('/api/v1/flags');
  const others = outcome?.type === 'ok' ? outcome.value.items : [];
  const variations = others.flatMap((one) => one.variations.map(({ key }) => key));
  return (
    <StepsForm
      place={place}
      steps={(typed) => [
        {
          type: 'set_needs',
          needs: typed.all('needs.flag').map((key, at) => ({
            flag: key.trim(),
            variation: (typed.all('needs.variation')[at] ?? '').trim(),
          })),
        },
      ]}
      close={close}
      cancel={cancel}
    >
      <Note>{texts.needsMean}</Note>
      <Repeated first={needs.length} least={0} most={10} title={texts.oneNeed} add={texts.addNeed}>
        {(which) => (
          <>
            <Input
              name="needs.flag"
              label={texts.proposed.fields.key}
              value={needs[which]?.flag}
              suggestions={others.filter(({ key }) => key !== flag.key).map(({ key }) => key)}
            />
            <Input
              name="needs.variation"
              label={texts.variation}
              value={needs[which]?.variation}
              suggestions={[...new Set(variations)]}
            />
          </>
        )}
      </Repeated>
      <WrongNeeds />
    </StepsForm>
  );
}

function WrongNeeds() {
  const texts = useMessages().flagsPage;
  return useWrongIn('needs') === undefined ? null : <Alert>{texts.wrongNeeds}</Alert>;
}
