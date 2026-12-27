// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { Choices, Input, Select, TextArea, Tick } from './field.tsx';
import { hasTyped } from './typed-in.ts';

afterEach(cleanup);

const show = () => {
  const { container } = render(
    <>
      <form>
        <Input name="name" label="Name" value="Ana" />
        <TextArea name="about" label="About" value="Hello" />
        <Select
          name="size"
          label="Size"
          value="b"
          choices={[
            ['a', 'Small'],
            ['b', 'Large'],
          ]}
        />
        <Select
          name="day"
          label="Day"
          choices={[
            ['1', 'Monday'],
            ['2', 'Tuesday'],
          ]}
        />
        <Tick name="news" label="News" on />
        <Choices
          name="way"
          label="Way"
          kind="one"
          chosen={['x']}
          choices={[
            ['x', 'By bus'],
            ['y', 'On foot'],
          ]}
        />
      </form>
      <form role="search">
        <Input name="search" label="Find" />
      </form>
    </>,
  );
  return container;
};

it('finds nothing in a form as it was opened, or in what someone looks for', () => {
  const place = show();
  expect(hasTyped(place)).toBe(false);
  fireEvent.change(screen.getByLabelText('Find'), { target: { value: 'Dee' } });
  expect(hasTyped(place)).toBe(false);
});

it.each([
  ['Name', { value: 'Bea' }],
  ['About', { value: '' }],
  ['Size', { value: 'a' }],
  ['Day', { value: '2' }],
])('finds what was typed or picked in %s', (label, target) => {
  const place = show();
  fireEvent.change(screen.getByLabelText(label), { target });
  expect(hasTyped(place)).toBe(true);
});

it.each(['News', 'On foot'])('finds what was ticked at %s', (label) => {
  const place = show();
  fireEvent.click(screen.getByLabelText(label));
  expect(hasTyped(place)).toBe(true);
});
