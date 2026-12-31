import { expect, it } from 'vitest';
import { placeAt } from './place-at.ts';

it('puts the same path, query and fragment at another plain origin', () => {
  const here = 'https://old.example/clients/per_1?show=blocked#top';
  expect(placeAt('https://new.example', here)).toBe(
    'https://new.example/clients/per_1?show=blocked#top',
  );
  expect(placeAt('https://new.example/', 'https://old.example/')).toBe('https://new.example/');
  expect(placeAt('http://localhost:3000', 'https://old.example/prices')).toBe(
    'http://localhost:3000/prices',
  );
  expect(placeAt('http://127.0.0.1:8787', 'https://old.example/prices')).toBe(
    'http://127.0.0.1:8787/prices',
  );
});

it('never follows an address that is no plain https origin, or the own one', () => {
  const here = 'https://studio.example/clients/per_1?x=1#top';
  for (const address of [
    'javascript:alert(1)',
    'https://user@new.example',
    'https://user:secret@new.example',
    'https://new.example/x',
    'https://new.example?x=1',
    'https://new.example#top',
    'https://new.example?',
    'https://new.example#',
    'http://new.example',
    'https://studio.example',
    'https://studio.example/',
    'not a url',
  ]) {
    expect(placeAt(address, here)).toBeNull();
  }
});
