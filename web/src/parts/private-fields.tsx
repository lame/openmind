import { type ReactNode, useState } from 'react';
import { useRead } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import type { Typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import { SelectField } from './form.tsx';
import type { Studio } from './own-studios.tsx';
import { PersonPicker } from './person-picker.tsx';
import { Shown } from './shown.tsx';
import { type OfficeOption, useOfficeOptions, useStaff } from './staff.ts';
import { Select } from '../ui/field.tsx';
import { Button, Note, Row, Stack } from '../ui/page.tsx';

/** What a form needs to know of who a private session is for. */
export interface PrivatePerson {
  readonly person_id: string;
  readonly given_name: string;
  readonly family_name: string;
}

/** What a form for a private session is about, once it is known. */
export interface Private {
  readonly person: PrivatePerson;
  readonly option: OfficeOption;
  /** What the fields ask, as the server names it. */
  readonly read: (typed: Typed) => {
    readonly studio_id: string;
    readonly person_id: string;
    readonly appointment_option_id: string;
    readonly instructor_id: string;
    readonly client_place_id: string | null;
  };
  /** Who it is, what, with whom and where. */
  readonly fields: ReactNode;
  /** Goes back to choose someone else. */
  readonly other: ReactNode;
}

/** Asks first for whom it is, then for what. */
export function PrivateFor({
  studio,
  cancel,
  option: fixedOption,
  person: knownPerson,
  teacher,
  placeId,
  onInstructor,
  children,
}: {
  studio: Studio;
  cancel: ReactNode;
  /** A kind that is already chosen, so it is not asked for here. */
  option?: OfficeOption | undefined;
  /** Someone already known, so they are not searched for here. */
  person?: PrivatePerson | undefined;
  /** The one who gives it to begin with. */
  teacher?: string | undefined;
  /** Where it is to begin with, when it is at the client's place. */
  placeId?: string | null | undefined;
  onInstructor?: ((id: string) => void) | undefined;
  children: (chosen: Private) => ReactNode;
}) {
  const texts = useMessages().deskPage;
  const { options, reading } = useOfficeOptions();
  const [person, setPerson] = useState<PrivatePerson | undefined>(knownPerson);
  const [optionId, setOptionId] = useState<string>();
  const option =
    fixedOption ??
    options.find(({ appointment_option_id }) => appointment_option_id === optionId) ??
    options[0];
  if (person === undefined || option === undefined) {
    return (
      <Stack>
        <Shown reading={reading}>
          {({ items }) =>
            items.length === 0 ? (
              <p>{texts.noOptions}</p>
            ) : (
              <PersonPicker label={texts.findPerson} onPick={setPerson} />
            )
          }
        </Shown>
        <Row>{cancel}</Row>
      </Stack>
    );
  }
  return children({
    person,
    option,
    read: (typed) => ({
      studio_id: studio.studio_id,
      person_id: person.person_id,
      appointment_option_id: option.appointment_option_id,
      instructor_id: typed.text('instructor_id'),
      client_place_id: typed.maybe('client_place_id'),
    }),
    fields: (
      <Fields
        studio={studio}
        person={person}
        option={option}
        isOptionFixed={fixedOption !== undefined}
        teacher={teacher}
        placeId={placeId}
        onOption={setOptionId}
        onInstructor={onInstructor}
      />
    ),
    other: (
      <Button
        quiet
        onPress={() => {
          setPerson(undefined);
        }}
      >
        {texts.other}
      </Button>
    ),
  });
}

interface FieldsProps {
  readonly studio: Studio;
  readonly person: PrivatePerson;
  readonly option: OfficeOption;
  readonly isOptionFixed: boolean;
  readonly teacher?: string | undefined;
  readonly placeId?: string | null | undefined;
  readonly onOption: (id: string) => void;
  readonly onInstructor?: ((id: string) => void) | undefined;
}

function Fields(input: FieldsProps) {
  const { studio, person, option, isOptionFixed, teacher, placeId, onOption, onInstructor } = input;
  const texts = useMessages().deskPage;
  const { options, nameOf } = useOfficeOptions();
  const { staff } = useStaff(studio.studio_id);
  const { appointment_option_id } = option;
  const able = staff.filter((one) =>
    option.option.staff.some(({ person_id }) => person_id === one.person_id),
  );
  return (
    <>
      <strong>{fullName(person)}</strong>
      {!isOptionFixed && (
        <Select
          name="appointment_option_id"
          label={texts.option}
          value={appointment_option_id}
          choices={options.map(({ appointment_option_id: id }) => [id, nameOf(id) ?? '…'])}
          onPick={onOption}
        />
      )}
      <SelectField
        key={`${appointment_option_id} ${able.length}`}
        name="instructor_id"
        label={texts.instructor}
        value={teacher ?? able[0]?.person_id}
        choices={able.map((one) => [one.person_id, fullName(one)])}
        {...(onInstructor === undefined ? {} : { onPick: onInstructor })}
      />
      {option.option.held_at === 'client' && (
        <WhichPlace studio={studio.studio_id} person={person.person_id} placeId={placeId} />
      )}
    </>
  );
}

const placeChosen = (
  items: readonly { readonly client_place_id: string }[],
  placeId: string | null | undefined,
): string | undefined =>
  placeId != null && items.some((one) => one.client_place_id === placeId)
    ? placeId
    : items[0]?.client_place_id;

function WhichPlace({
  studio,
  person,
  placeId,
}: {
  studio: string;
  person: string;
  placeId?: string | null | undefined;
}) {
  const texts = useMessages().deskPage;
  const reading = useRead('/api/v1/people/places', { studio_id: studio, person_id: person });
  return (
    <Shown reading={reading}>
      {({ items }) =>
        items.length === 0 ? (
          <Note>{texts.noPlace}</Note>
        ) : (
          <SelectField
            name="client_place_id"
            label={texts.place}
            value={placeChosen(items, placeId)}
            choices={items.map((one) => [one.client_place_id, one.label])}
          />
        )
      }
    </Shown>
  );
}
