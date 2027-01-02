import { type ReactNode, useEffect, useMemo, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import type { Taken } from '../../domain/clashes.ts';
import { onClock, placeInWeek } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Service } from '../../parts/company.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS, type Plan } from '../../parts/plan-fields.tsx';
import type { OfficeOption } from '../../parts/staff.ts';
import type { Leaving } from '../../ui/side-panel.tsx';
import { type ChoiceGroup, Select } from '../../ui/field.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button } from '../../ui/page.tsx';
import type { Session, StaffLine } from './columns.ts';
import { useHeldPart } from './held.ts';
import { clashWords, useClashLook } from './moving-text.ts';
import { ClassPlanForm, PrivatePlanForm } from './plan-forms.tsx';
import {
  classPlanFor,
  clashOfMark,
  markOf,
  type Often,
  privateMinutesOf,
  privateTeacherFor,
  takenOf,
} from './plan-values.ts';
import type { Moving } from './use-moving.ts';
import type { PlanOpen, Planning } from './use-planning.ts';
import { outsideHoursWords, useTeacherHours } from './use-teacher-hours.ts';
import style from './plan-body.module.css';

type Series = Schemas['SeriesInfo'];
type DayName = Schemas['Day'];

interface Choice {
  readonly key: string;
  readonly kind: 'class' | 'private';
  readonly id: string;
  readonly label: string;
}

interface ClassState {
  readonly serviceId: string;
  readonly plan: Plan;
}

interface ChoiceInput {
  readonly classes: readonly Service[];
  readonly options: readonly OfficeOption[];
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly nameOf: (id: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
}

const classKey = (id: string): string => `class:${id}`;
const privateKey = (id: string): string => `private:${id}`;

function choicesOf(input: ChoiceInput): readonly Choice[] {
  const classChoices = input.canEdit
    ? input.classes.map(
        (one): Choice => ({
          key: classKey(one.service_id),
          kind: 'class',
          id: one.service_id,
          label: input.nameOf(one.service_id),
        }),
      )
    : [];
  const privateChoices = input.mayBook
    ? input.options.map(
        (one): Choice => ({
          key: privateKey(one.appointment_option_id),
          kind: 'private',
          id: one.appointment_option_id,
          label:
            input.nameOfOption(one.appointment_option_id) ?? input.nameOf(one.option.service_id),
        }),
      )
    : [];
  return [...classChoices, ...privateChoices];
}

function groupOf(
  choices: readonly Choice[],
  kind: Choice['kind'],
  label: string,
): ChoiceGroup | undefined {
  const own = choices
    .filter((one) => one.kind === kind)
    .map((one) => [one.key, one.label] as const);
  return own.length === 0 ? undefined : { label, choices: own };
}

function groupsOf(
  choices: readonly Choice[],
  labels: { readonly classes: string; readonly privates: string },
): readonly ChoiceGroup[] {
  return [
    groupOf(choices, 'class', labels.classes),
    groupOf(choices, 'private', labels.privates),
  ].filter((one): one is ChoiceGroup => one !== undefined);
}

function copyKeyOf(open: PlanOpen): string | undefined {
  if (open.copy === undefined) {
    return undefined;
  }
  return open.copy.appointment_option_id != null
    ? privateKey(open.copy.appointment_option_id)
    : classKey(open.copy.service_id);
}

interface ClassStateInput {
  readonly serviceId: string;
  readonly classes: readonly Service[];
  readonly date: string;
  readonly time: string;
  readonly open: PlanOpen;
  readonly series: readonly Series[];
  readonly sessions: readonly Session[];
}

function classStateFor(input: ClassStateInput): ClassState | undefined {
  const service = input.classes.find((one) => one.service_id === input.serviceId);
  if (service === undefined) {
    return undefined;
  }
  return {
    serviceId: service.service_id,
    plan: classPlanFor({
      service,
      day: input.date,
      time: input.time,
      spanMinutes: input.open.spanMinutes,
      target: input.open.target,
      copy: input.open.copy,
      series: input.series,
      sessions: input.sessions,
    }),
  };
}

interface Parts {
  readonly selected: Choice | undefined;
  readonly service: Service | undefined;
  readonly option: OfficeOption | undefined;
}

function partsOf(input: {
  readonly choices: readonly Choice[];
  readonly picked: string | undefined;
  readonly initial: Choice | undefined;
  readonly classes: readonly Service[];
  readonly options: readonly OfficeOption[];
}): Parts {
  const { choices, picked, initial, classes, options } = input;
  const selected = choices.find((one) => one.key === picked) ?? initial;
  const service =
    selected?.kind === 'class' ? classes.find((one) => one.service_id === selected.id) : undefined;
  const option =
    selected?.kind === 'private'
      ? options.find((one) => one.appointment_option_id === selected.id)
      : undefined;
  return { selected, service, option };
}

interface PrivateInfo {
  readonly minutes: number;
  readonly teacher: string | undefined;
  readonly copy: Session | undefined;
  readonly name: string;
}

interface PrivateInput {
  readonly option: OfficeOption | undefined;
  readonly open: PlanOpen;
  readonly staff: readonly StaffLine[];
  readonly teacherBasis: { readonly day: string; readonly time: string };
  readonly teacherPick: { readonly optionId: string; readonly teacher: string } | undefined;
  readonly others: readonly Taken[];
  readonly nameOf: (id: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
}

function privateInfoOf(input: PrivateInput): PrivateInfo {
  const copy = input.open.copy?.appointment_option_id != null ? input.open.copy : undefined;
  if (input.option === undefined) {
    return { minutes: 0, teacher: undefined, copy, name: '' };
  }
  const minutes = privateMinutesOf(input.option, input.open.copy);
  const defaultTeacher = privateTeacherFor({
    option: input.option,
    staff: input.staff,
    target: input.open.target,
    day: input.teacherBasis.day,
    time: input.teacherBasis.time,
    minutes,
    others: input.others,
    copy: input.open.copy,
  });
  const picked = input.teacherPick;
  const teacher =
    picked?.optionId === input.option.appointment_option_id ? picked.teacher : defaultTeacher;
  const name =
    input.nameOfOption(input.option.appointment_option_id) ??
    input.nameOf(input.option.option.service_id);
  return { minutes, teacher, copy, name };
}

interface MarkValues {
  readonly date: string;
  readonly time: string;
  readonly minutes: number;
  readonly who: string | null;
  readonly room: string | null;
  readonly isPrivate: boolean;
  readonly name: string;
}

function markValuesOf(input: {
  readonly date: string;
  readonly time: string;
  readonly selected: Choice | undefined;
  readonly className: string;
  readonly activeClass: ClassState | undefined;
  readonly privateInfo: PrivateInfo;
}): MarkValues {
  if (input.selected === undefined) {
    return {
      date: input.date,
      time: input.time,
      minutes: 0,
      who: null,
      room: null,
      isPrivate: false,
      name: '',
    };
  }
  if (input.selected.kind === 'private') {
    return {
      date: input.date,
      time: input.time,
      minutes: input.privateInfo.minutes,
      who: input.privateInfo.teacher ?? null,
      room: null,
      isPrivate: true,
      name: input.privateInfo.name,
    };
  }
  return {
    date: input.date,
    time: input.time,
    minutes: input.activeClass?.plan.minutes ?? 0,
    who: input.activeClass?.plan.instructor_id ?? null,
    room: input.activeClass?.plan.room_id ?? null,
    isPrivate: false,
    name: input.className,
  };
}

function usePlanMark(planning: Planning, values: MarkValues): void {
  const { date, time, minutes, who, room, isPrivate, name } = values;
  const mark = useMemo(
    () => markOf({ date, time, minutes, who, room, isPrivate, name }),
    [date, time, minutes, who, room, isPrivate, name],
  );
  useEffect(() => {
    planning.mark.set(mark);
  }, [planning.mark, mark]);
  useEffect(
    () => () => {
      planning.mark.set(undefined);
    },
    [planning.mark],
  );
}

export interface PlanBodyProps {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly classes: readonly Service[];
  readonly options: readonly OfficeOption[];
  readonly series: readonly Series[];
  readonly nameOf: (id: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
  readonly open: PlanOpen;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly planning: Planning;
  readonly moving: Moving;
  readonly leaving: Leaving;
  readonly onClose: () => void;
}

function initialClassStateOf(input: {
  readonly initial: Choice | undefined;
  readonly classes: readonly Service[];
  readonly open: PlanOpen;
  readonly series: readonly Series[];
  readonly sessions: readonly Session[];
}): ClassState | undefined {
  if (input.initial?.kind !== 'class') {
    return undefined;
  }
  return classStateFor({
    serviceId: input.initial.id,
    classes: input.classes,
    date: input.open.day,
    time: input.open.time,
    open: input.open,
    series: input.series,
    sessions: input.sessions,
  });
}

interface ChooseInput {
  readonly key: string;
  readonly choices: readonly Choice[];
  readonly classes: readonly Service[];
  readonly date: string;
  readonly time: string;
  readonly open: PlanOpen;
  readonly series: readonly Series[];
  readonly sessions: readonly Session[];
  readonly setClassState: (state: ClassState) => void;
  readonly setRepeatDays: (days: readonly DayName[]) => void;
  readonly setTeacherBasis: (basis: { readonly day: string; readonly time: string }) => void;
  readonly setTeacherPick: (pick: undefined) => void;
  readonly setPicked: (key: string) => void;
}

function chooseWhat(input: ChooseInput): void {
  const choice = input.choices.find((one) => one.key === input.key);
  if (choice === undefined) {
    return;
  }
  if (choice.kind === 'class') {
    const next = classStateFor({
      serviceId: choice.id,
      classes: input.classes,
      date: input.date,
      time: input.time,
      open: input.open,
      series: input.series,
      sessions: input.sessions,
    });
    if (next !== undefined) {
      input.setClassState(next);
    }
    input.setRepeatDays(DAYS.filter((_, index) => index === placeInWeek(input.date)));
  } else {
    input.setTeacherBasis({ day: input.date, time: input.time });
    input.setTeacherPick(undefined);
  }
  input.setPicked(input.key);
}

function usePlanBodyState(props: PlanBodyProps) {
  const { classes, options, open, sessions, series } = props;
  const { canEdit, mayBook, staff, planning } = props;
  const choices = choicesOf({
    classes,
    options,
    canEdit,
    mayBook,
    nameOf: props.nameOf,
    nameOfOption: props.nameOfOption,
  });
  const initial = choices.find((one) => one.key === copyKeyOf(open)) ?? choices[0];
  const [picked, setPicked] = useState<string | undefined>(undefined);
  const [date, setDate] = useState(open.day);
  const [time, setTime] = useState(open.time);
  const [often, setOften] = useState<Often>(
    open.source === 'place' || open.source === 'copy' ? 'once' : 'weekly',
  );
  const [repeatDays, setRepeatDays] = useState<readonly DayName[]>(() =>
    DAYS.filter((_, index) => index === placeInWeek(open.day)),
  );
  const [classState, setClassState] = useState<ClassState | undefined>(() =>
    initialClassStateOf({ initial, classes, open, series, sessions }),
  );
  const [teacherBasis, setTeacherBasis] = useState({ day: open.day, time: open.time });
  const [teacherPick, setTeacherPick] = useState<{
    readonly optionId: string;
    readonly teacher: string;
  }>();
  const parts = partsOf({ choices, picked, initial, classes, options });
  const activeClass =
    parts.service !== undefined && classState?.serviceId === parts.service.service_id
      ? classState
      : undefined;
  const others = useMemo(() => takenOf(sessions), [sessions]);
  const privateInfo = privateInfoOf({
    option: parts.option,
    open,
    staff,
    teacherBasis,
    teacherPick,
    others,
    nameOf: props.nameOf,
    nameOfOption: props.nameOfOption,
  });
  const className = parts.service === undefined ? '' : props.nameOf(parts.service.service_id);
  usePlanMark(
    planning,
    markValuesOf({
      date,
      time,
      selected: parts.selected,
      className,
      activeClass,
      privateInfo,
    }),
  );
  return {
    choices,
    parts,
    activeClass,
    privateInfo,
    className,
    date,
    time,
    setDate,
    setTime,
    often,
    setOften,
    repeatDays,
    onPickWhat: (key: string) => {
      chooseWhat({
        key,
        choices,
        classes,
        date,
        time,
        open,
        series,
        sessions,
        setClassState,
        setRepeatDays,
        setTeacherBasis,
        setTeacherPick,
        setPicked,
      });
    },
    onPlanChange: (plan: Plan) => {
      if (parts.selected?.kind !== 'class') {
        return;
      }
      setClassState({ serviceId: parts.selected.id, plan });
      setTime(plan.time);
    },
    onInstructor: (id: string) => {
      if (parts.option === undefined) {
        return;
      }
      setTeacherPick({ optionId: parts.option.appointment_option_id, teacher: id });
    },
  };
}

interface PlanFieldsProps {
  readonly state: ReturnType<typeof usePlanBodyState>;
  readonly props: PlanBodyProps;
  readonly cancel: ReactNode;
}

function PlanFieldsFor({ state, props, cancel }: PlanFieldsProps) {
  const { parts, activeClass, privateInfo } = state;
  if (parts.selected?.kind === 'class') {
    if (parts.service === undefined || activeClass === undefined) {
      return null;
    }
    return (
      <ClassPlanForm
        studio={props.studio}
        service={parts.service}
        name={state.className}
        plan={activeClass.plan}
        onPlanChange={state.onPlanChange}
        date={state.date}
        onDate={state.setDate}
        often={state.often}
        onOften={state.setOften}
        repeatDays={state.repeatDays}
        cancel={cancel}
        onFinish={(result) => {
          props.planning.finish(props.open.id, result);
        }}
      />
    );
  }
  if (parts.option === undefined) {
    return null;
  }
  return (
    <PrivatePlanForm
      studio={props.studio}
      option={parts.option}
      name={privateInfo.name}
      date={state.date}
      onDate={state.setDate}
      time={state.time}
      onTime={state.setTime}
      minutes={privateInfo.minutes}
      teacher={privateInfo.teacher}
      onInstructor={state.onInstructor}
      knownPerson={privateInfo.copy?.client ?? undefined}
      placeId={privateInfo.copy?.client_place_id ?? null}
      cancel={cancel}
      onFinish={(result) => {
        props.planning.finish(props.open.id, result);
      }}
    />
  );
}

/** Says in the form too what is in the way, because the grid only shows it. */
function InTheWay({ planning, moving, studio, staff, sessions }: PlanBodyProps) {
  const look = useClashLook({ moving, studio, staff, sessions });
  const { now } = usePlatform();
  const mark = useHeldPart(planning.mark, (one) => one);
  const who = mark?.isPrivate === true ? mark.spot.who : null;
  const lines = useTeacherHours(studio, who);
  const clash =
    mark === undefined ? undefined : clashOfMark(mark, sessions, onClock(studio.time_zone, now()));
  const words =
    mark === undefined
      ? undefined
      : clash !== undefined
        ? clashWords(clash, mark.spot, look)
        : outsideHoursWords({ lines, spot: mark.spot, staff, texts: look.texts });
  return (
    <p role="status" className={style['inTheWay']}>
      {words}
    </p>
  );
}

/** What is being planned, and the fields of one class or one private session. */
export function PlanBody(props: PlanBodyProps) {
  const messages = useMessages();
  const texts = messages.schedulePage;
  const state = usePlanBodyState(props);
  if (state.parts.selected === undefined) {
    return null;
  }
  const cancel = (
    <Button
      quiet
      onPress={() => {
        props.leaving.leave(props.onClose);
      }}
    >
      {messages.cancel}
    </Button>
  );
  const groups = groupsOf(state.choices, { classes: texts.classes, privates: texts.privates });
  return (
    <>
      <Select
        name="what"
        label={texts.what}
        value={state.parts.selected.key}
        choices={[]}
        groups={groups}
        holds
        onPick={state.onPickWhat}
      />
      <InTheWay {...props} />
      <PlanFieldsFor state={state} props={props} cancel={cancel} />
    </>
  );
}
