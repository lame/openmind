import { isFields, type Json } from './json.ts';

/** How the copy of every change with another company stands. */
export interface LedgerFacts {
  /** `wrong`: something of its settings is missing or can't be right. */
  readonly is_set: 'off' | 'wrong' | 'on';
  readonly is_late: boolean;
  readonly is_copy_late: boolean;
  /** The weekly proof found a difference, or none came to an end for a long time. */
  readonly is_unproven: boolean;
  /** It was on not long ago and is not any more. */
  readonly is_off: boolean;
  /** When something last arrived there. */
  readonly arrived_at: string | null;
  /** The moment that the newest full copy there shows. */
  readonly copied_at: string | null;
  /** The moment of the last full copy that was proven, or of the first one. */
  readonly proven_at: string | null;
}

/** Where the Worker sends, as its settings say it. */
export interface LedgerTo {
  readonly bucket: string | null;
  readonly region: string | null;
  readonly key_id: string | null;
}

const textOrNull = (value: Json | undefined): string | null =>
  typeof value === 'string' ? value : null;

/** Releases from before it say nothing of it. */
export function ledgerOf(value: Json | undefined): LedgerFacts | null {
  if (value === undefined || !isFields(value)) {
    return null;
  }
  const { is_set, is_late, is_copy_late, proof, is_off } = value;
  if (is_set !== 'off' && is_set !== 'wrong' && is_set !== 'on') {
    return null;
  }
  return {
    is_set,
    is_late: is_late === true,
    is_copy_late: is_copy_late === true,
    is_unproven: proof === 'wrong',
    is_off: is_off === true,
    arrived_at: textOrNull(value['arrived_at']),
    copied_at: textOrNull(value['copied_at']),
    proven_at: textOrNull(value['proven_at']),
  };
}

/** `null` if nothing is set, or the release is older than this. */
export function ledgerToOf(value: Json | undefined): LedgerTo | null {
  if (value === undefined || !isFields(value)) {
    return null;
  }
  const [bucket, region] = [textOrNull(value['bucket']), textOrNull(value['region'])];
  return { bucket, region, key_id: textOrNull(value['key_id']) };
}

interface Said {
  readonly status: 'ok' | 'look' | 'wrong';
  readonly text: string;
}

const NAMES =
  'LEDGER_BUCKET, LEDGER_REGION, LEDGER_KEY_ID and LEDGER_KEY (and LEDGER_ENDPOINT, if it is another company than Amazon)';

function whileOn(ledger: LedgerFacts): Said {
  const { arrived_at, copied_at } = ledger;
  const since =
    arrived_at === null ? 'Nothing has arrived there yet.' : `The last came at ${arrived_at}.`;
  const copy =
    copied_at === null
      ? 'There is no full copy there yet, and without one nothing could be rebuilt from it.'
      : `The newest full copy there is from ${copied_at}.`;
  if (ledger.is_late) {
    return {
      status: 'wrong',
      text: `Changes do not reach the copy with the other company. ${since} Nothing is lost, they wait in the database. Look in the logs of the Worker at Cloudflare for "ledger.": they say what that company answers.`,
    };
  }
  if (ledger.is_copy_late) {
    return {
      status: 'wrong',
      text: `The copy with the other company gets every change, but no new full copy. ${copy} Run npx openmind-host backup, and wait a quarter of an hour. If this stays, look in the logs of the Worker at Cloudflare.`,
    };
  }
  if (ledger.is_unproven) {
    return {
      status: 'wrong',
      text: `The weekly check of the copy with the other company did not end well, has not ended for two weeks, or what it replaced could not be cleared. Or an uploaded file, such as a picture, could not be copied or is gone. The last copy that is known to be good is from ${ledger.proven_at ?? 'an unknown time'}. Nothing is deleted there meanwhile. Look in the logs of the Worker at Cloudflare for "ledger.": a line with "proof" says what differs, one with the name of a file that it is missing or that somebody marked it as replaced, and one with "ledger.mark" that our key there lacks the right to mark files as replaced. A line with "files.lost" names an uploaded file that is neither in your bucket nor there: take the picture or clip that no longer shows away in Openmind, and add it again. One with "files.not_ours" names a file there that somebody else wrote over ours: find out who has the key. If a proof failed and you know why, npx openmind-host ledger-anew --yes begins with a new full copy.`,
    };
  }
  if (arrived_at === null || copied_at === null) {
    return {
      status: 'look',
      text: `The copy of every change with another company has just begun. ${since} ${copy} Run doctor again in a quarter of an hour.`,
    };
  }
  return {
    status: 'ok',
    text: `Every change is copied to another company. ${since} ${copy}`,
  };
}

/** What doctor says of it. Nothing where there is none, because a studio can run without it. */
export function ledgerWords(ledger: LedgerFacts | null): readonly Said[] {
  if (ledger?.is_set === 'on') {
    return [whileOn(ledger)];
  }
  if (ledger?.is_set === 'wrong') {
    return [
      {
        status: 'wrong',
        text: `The settings for the copy of every change with another company can't be right, so nothing is sent there. Run npx openmind-host ledger-on with --bucket, --region and --key-file, or look at ${NAMES} of the Worker.`,
      },
    ];
  }
  if (ledger?.is_off === true) {
    return [
      {
        status: 'wrong',
        text: `The copy of every change with another company was on, and its settings are gone, so nothing is sent there any more. Run npx openmind-host ledger-on with --bucket, --region and --key-file, or give the Worker ${NAMES} again. If you turned it off on purpose, this is said for 30 days.`,
      },
    ];
  }
  return [];
}
