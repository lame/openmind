import { useState } from 'react';
import { hoursTyped, minutesOf } from '../../domain/hours.ts';
import { earlier } from '../../domain/order.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Button, Note, Row, Section, Stack } from '../../ui/page.tsx';
import type { BoardInfo } from './place.ts';

interface Line {
  /** Names its fields, so no other line of either list has it. */
  readonly key: string;
  /** Missing for a new one. */
  readonly id: string | null;
  readonly name: string;
  readonly minutes?: number;
}

const linesOf = ({ lanes, kinds }: BoardInfo) => ({
  lanes: lanes.map(
    ({ task_lane_id: id, name }): Line => ({
      key: id,
      id,
      name,
    }),
  ),
  kinds: kinds.map(
    ({ task_kind_id: id, name, minutes }): Line => ({
      key: id,
      id,
      name,
      minutes,
    }),
  ),
});

const nameOf = ({ key }: Line): string => `name ${key}`;
const hoursOf = ({ key }: Line): string => `hours ${key}`;

/** The rows of the board and the kinds of task, for all studios. */
export function Lists({ board }: { board: BoardInfo }) {
  const [base, setBase] = useState(board);
  const [isSaved, setIsSaved] = useState(false);
  // Once saved, it begins again with what holds then. What a colleague changes meanwhile does not
  // take away what was typed here: the server refuses the older version.
  if (isSaved && board.version !== base.version) {
    setBase(board);
    setIsSaved(false);
  }
  return (
    <Form
      key={base.version}
      board={base}
      onDone={() => {
        setIsSaved(true);
      }}
    />
  );
}

function Form({ board, onDone }: { board: BoardInfo; onDone: () => void }) {
  const texts = useMessages().boardPage;
  const [lanes, setLanes] = useState<readonly Line[]>(() => linesOf(board).lanes);
  const [kinds, setKinds] = useState<readonly Line[]>(() => linesOf(board).kinds);
  const badHours = (typed: Typed): string[] =>
    kinds
      .map(hoursOf)
      .filter((name) => typed.text(name) !== '' && minutesOf(typed.text(name)) === null);
  return (
    <ActForm
      path="/api/v1/board/set-up"
      version={board.version}
      needs={() => [
        ...lanes.map(nameOf),
        ...kinds.flatMap((kind) => [nameOf(kind), hoursOf(kind)]),
      ]}
      misfits={badHours}
      onDone={onDone}
      // The server says which list is wrong, not which line.
      marks={{
        lanes: lanes.map(nameOf),
        kinds: kinds.flatMap((kind) => [nameOf(kind), hoursOf(kind)]),
      }}
      read={(typed, version) => ({
        version,
        lanes: lanes.map((lane) => ({
          task_lane_id: lane.id,
          name: typed.text(nameOf(lane)),
        })),
        kinds: kinds.map((kind) => ({
          task_kind_id: kind.id,
          name: typed.text(nameOf(kind)),
          minutes: minutesOf(typed.text(hoursOf(kind))) ?? 0,
        })),
      })}
    >
      <Note>{texts.listsWhy}</Note>
      <Section title={texts.rows}>
        <Lines lines={lanes} label={texts.row} add={texts.addRow} onChange={setLanes} />
      </Section>
      <Section title={texts.kinds}>
        <Lines
          lines={kinds}
          label={texts.kind}
          hours={texts.kindHours}
          add={texts.addKind}
          onChange={setKinds}
        />
      </Section>
      <Note>{texts.awayMeans}</Note>
    </ActForm>
  );
}

function Lines({
  lines,
  label,
  hours,
  add,
  onChange,
}: {
  lines: readonly Line[];
  label: (number: number) => string;
  /** Only kinds have them. */
  hours?: (number: number) => string;
  add: string;
  onChange: (lines: readonly Line[]) => void;
}) {
  const texts = useMessages().boardPage;
  const [made, setMade] = useState(0);
  return (
    <Stack>
      {lines.map((line, at) => (
        <Row key={line.key}>
          <TextField name={nameOf(line)} label={label(at + 1)} value={line.name} />
          {hours !== undefined && (
            <TextField
              name={hoursOf(line)}
              label={hours(at + 1)}
              value={hoursTyped(line.minutes)}
            />
          )}
          {at > 0 && (
            <Button
              quiet
              said={texts.earlier(label(at + 1))}
              onPress={() => {
                onChange(earlier(lines, at));
              }}
            >
              {texts.earlierShort}
            </Button>
          )}
          <Button
            quiet
            said={texts.takeAway(label(at + 1))}
            onPress={() => {
              onChange(lines.filter((one) => one !== line));
            }}
          >
            {texts.takeAwayShort}
          </Button>
        </Row>
      ))}
      <Row>
        <Button
          quiet
          onPress={() => {
            setMade(made + 1);
            onChange([...lines, { key: `${add} ${String(made)}`, id: null, name: '' }]);
          }}
        >
          {add}
        </Button>
      </Row>
    </Stack>
  );
}
