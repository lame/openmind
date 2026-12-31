import { describe, expect, it } from 'vitest';
import { crossings, readPackages } from './layers.ts';

const uses = (name: string, dependency: string, kind: string | null = null) =>
  crossings([{ name: `openmind-${name}`, dependencies: [{ name: dependency, kind }] }]);

describe('check-layers', () => {
  it('lets each crate use the ones below it, and outside crates', () => {
    expect(uses('app', 'openmind-ports')).toEqual([]);
    expect(uses('api', 'openmind-store')).toEqual([]);
    expect(uses('core', 'jiff')).toEqual([]);
  });

  it('refuses a use that goes up or sideways', () => {
    expect(uses('core', 'openmind-ports')).toEqual(['core may not use ports']);
    expect(uses('app', 'openmind-store')).toEqual(['app may not use store']);
    expect(uses('store', 'openmind-adapters', 'dev')).toEqual(['store may not use adapters']);
  });

  it('keeps the fakes in tests, and Cloudflare in the Worker crates', () => {
    expect(uses('app', 'openmind-testkit', 'dev')).toEqual([]);
    expect(uses('app', 'openmind-testkit')).toEqual(['app may not use testkit']);
    expect(uses('app', 'worker')).toEqual(['app may not use worker']);
    expect(uses('api', 'worker')).toEqual([]);
    expect(uses('store', 'rusqlite', 'dev')).toEqual(['store may not use rusqlite']);
    expect(uses('core', 'cedar-policy')).toEqual(['core may not use cedar-policy']);
    expect(uses('policy', 'cedar-policy')).toEqual([]);
  });

  it('lets the front door and control plane use cloud and the Workers runtime', () => {
    expect(uses('front', 'openmind-cloud')).toEqual([]);
    expect(uses('front', 'openmind-store')).toEqual(['front may not use store']);
    expect(uses('front', 'worker')).toEqual([]);
    expect(uses('control', 'openmind-cloud')).toEqual([]);
    expect(uses('control', 'openmind-store')).toEqual([]);
    expect(uses('control', 'worker')).toEqual([]);
  });

  it('asks for a row for a new crate', () => {
    expect(uses('extra', 'serde')).toHaveLength(1);
  });

  it('refuses an answer it does not understand', () => {
    expect(() => readPackages('{"packages":[{"name":1}]}')).toThrow('another shape');
    expect(() => readPackages('{"packages":[]}')).toThrow('another shape');
  });
});
