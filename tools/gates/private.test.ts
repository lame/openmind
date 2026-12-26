import { describe, expect, it } from 'vitest';
import { privateData } from './private.ts';

// Joined here, so this file does not hold what it looks for.
const realEmail = ['someone', 'gmail.com'].join('@');
const realPhone = ['305', '867', '5309'].join('-');

const check = (text: string, path = 'a.ts', bytes = text.length) =>
  privateData([{ path, bytes, text }]);

describe('check-private', () => {
  it('refuses a real-looking address and says where, not what', () => {
    expect(check(`one\nwrite to ${realEmail}`)).toEqual([
      'a.ts:2: an email address outside example.com',
    ]);
  });

  it('refuses a real-looking phone number in each usual form', () => {
    for (const phone of [
      realPhone,
      '(305) 867-' + '5309',
      '+1305' + '8675309',
      '305.867.' + '5309',
    ]) {
      expect(check(`call ${phone} now`), phone).toHaveLength(1);
    }
  });

  it('lets made-up details pass', () => {
    expect(check('ana@example.com, bo@studio.example, 305-555-0142, +13055550199')).toEqual([]);
  });

  it('does not take package names, times or ids for private data', () => {
    const text = 'npm i @types/node@22.20.8; 2027-01-02T03:30:00Z; 1511917995123; wrangler@4.177.0';
    expect(check(text)).toEqual([]);
  });

  it('refuses a large file', () => {
    expect(check('', 'video.mp4', 500_001)).toEqual(['video.mp4: larger than 500000 bytes']);
    expect(check('', 'generated/openapi.json', 500_001)).toEqual([]);
    expect(check('', 'web/src/api/generated.ts', 500_001)).toEqual([]);
    expect(check('', 'web/src/api/client.ts', 500_001)).toHaveLength(1);
    expect(check(realEmail, 'generated/openapi.json', 1)).toHaveLength(1);
    expect(check(realEmail, 'web/src/api/generated.ts', 1)).toHaveLength(1);
  });

  it('leaves lock files alone', () => {
    expect(check(realEmail, 'package-lock.json', 900_000)).toEqual([]);
  });
});
