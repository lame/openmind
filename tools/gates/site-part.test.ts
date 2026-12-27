import { expect, it } from 'vitest';
import { forSites } from './site-part.ts';

const to = (name: string) => ({ $ref: `#/components/schemas/${name}` });
const answers = (name: string, forSite: boolean) => ({
  get: { 'x-studio-sites': forSite, responses: { 200: to(name) } },
});

it('keeps what a website may call, with every type that this needs', () => {
  const api = {
    openapi: '3.1.0',
    paths: { '/schedule': answers('Classes', true), '/people': answers('People', false) },
    components: {
      schemas: {
        Classes: { items: [to('Class')] },
        Class: { properties: { next: to('Class') } },
        People: { items: to('Person') },
        Person: {},
      },
    },
  };
  const { Classes, Class } = api.components.schemas;
  expect(JSON.parse(forSites(JSON.stringify(api)))).toEqual({
    openapi: '3.1.0',
    paths: { '/schedule': api.paths['/schedule'] },
    components: { schemas: { Classes, Class } },
  });
});
