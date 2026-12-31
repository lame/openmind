import type { Lasting } from '../api/send-video.ts';
import { held, type Held, quietly } from './held.ts';
import { fieldOf, type Meeting, type Shared, textOf } from './kit.ts';
import { sharedIn } from './shared.ts';

const CHOICE = 'openmind.captions';
/** After this much silence the words go away. */
const SILENCE = 6_000;
const MOST_LINES = 6;
const LONGEST_LINE = 400;

interface Line {
  readonly who: string;
  readonly id: string;
  readonly name: string;
  readonly text: string;
  readonly isPartial: boolean;
}

/** What one person said without a break. */
export interface Turn {
  readonly name: string;
  readonly text: string;
}

export interface CaptionsState {
  /** Nothing shows before the first words, because a room may have none. */
  readonly isThere: boolean;
  /** The reader's own choice. */
  readonly isOn: boolean;
  /** Stopped for everyone. */
  readonly isStopped: boolean;
  readonly turns: readonly Turn[];
  readonly hasFailed: boolean;
}

/** The end of a long text, from a whole word on. */
function endOf(text: string): string {
  if (text.length <= LONGEST_LINE) {
    return text;
  }
  const tail = text.slice(-LONGEST_LINE);
  return tail.slice(tail.indexOf(' ') + 1);
}

function lineOf(said: unknown): Line | null {
  const text = textOf(said, 'transcript').trim();
  const name = textOf(said, 'name').trim();
  return text === ''
    ? null
    : {
        who: textOf(said, 'peerId') || textOf(said, 'userId') || name,
        id: textOf(said, 'id'),
        name,
        text: endOf(text),
        isPartial: fieldOf(said, 'isPartialTranscript') === true,
      };
}

/** A sentence comes several times while it is spoken, and each time replaces the one before. */
export function withLine(lines: readonly Line[], line: Line): readonly Line[] {
  const at = lines.findLastIndex(({ who }) => who === line.who);
  const last = lines[at];
  const isSame = last !== undefined && (last.isPartial || (line.id !== '' && last.id === line.id));
  if (!isSame) {
    return [...lines, line].slice(-MOST_LINES);
  }
  // While someone else is in the middle of a sentence, theirs stays the last one.
  const goesLast = lines.at(-1)?.isPartial === false;
  return goesLast ? [...lines.toSpliced(at, 1), line] : lines.with(at, line);
}

const turnsOf = (lines: readonly Line[]): Turn[] => {
  const turns: { who: string; name: string; text: string }[] = [];
  for (const { who, name, text } of lines) {
    const last = turns.at(-1);
    if (last?.who === who) {
      last.text += ` ${text}`;
      last.name ||= name;
    } else {
      turns.push({ who, name, text });
    }
  }
  return turns.map(({ name, text }) => ({ name, text }));
};

/**
 * What the service writes down of what is said. Stopping them hides them for everyone. The service
 * goes on writing, because the kit has no way to tell it.
 */
export class Captions {
  readonly state: Held<CaptionsState>;
  readonly #meeting: Meeting;
  readonly #lasting: Lasting;
  readonly #shared: () => Promise<Shared>;
  #lines: readonly Line[] = [];
  #silence: ReturnType<typeof setTimeout> | undefined;
  #isListening = false;
  #isBusy = false;

  constructor(meeting: Meeting, { lasting, startsOn }: { lasting: Lasting; startsOn: boolean }) {
    const chosen = lasting.read(CHOICE);
    this.#meeting = meeting;
    this.#lasting = lasting;
    this.state = held<CaptionsState>({
      isThere: false,
      isOn: chosen === null ? startsOn : chosen === 'on',
      isStopped: false,
      turns: [],
      hasFailed: false,
    });
    this.#shared = sharedIn(meeting, 'captions', (store) => {
      this.#read(store);
    });
    this.#listen();
    meeting.self.on('roomJoined', () => {
      this.#listen();
      quietly(this.#shared);
    });
    quietly(this.#shared);
  }

  readonly toggle = (): void => {
    const isOn = !this.state.now().isOn;
    this.#lasting.put(CHOICE, isOn ? 'on' : 'off');
    this.#tell({ isOn });
  };

  readonly toggleForAll = async (): Promise<void> => {
    if (this.#isBusy) {
      return;
    }
    // What the button said when it was pressed, whatever the room says by then.
    const off = !this.state.now().isStopped;
    this.#isBusy = true;
    this.#tell({ hasFailed: false });
    try {
      const store = await this.#shared();
      await store.set('everyone', { off }, true, true);
      this.#read(store);
    } catch {
      this.#tell({ hasFailed: true });
    } finally {
      this.#isBusy = false;
    }
  };

  #tell(more: Partial<CaptionsState>): void {
    this.state.tell({ ...this.state.now(), ...more });
  }

  #listen(): void {
    const { ai } = this.#meeting;
    if (!this.#isListening && ai !== undefined) {
      this.#isListening = true;
      ai.on('transcript', (said) => {
        this.#hear(said);
      });
    }
  }

  #hear(said: unknown): void {
    const line = lineOf(said);
    if (line === null) {
      return;
    }
    if (this.state.now().isStopped) {
      this.#tell({ isThere: true });
      return;
    }
    this.#lines = withLine(this.#lines, line);
    this.#tell({ isThere: true, turns: turnsOf(this.#lines) });
    clearTimeout(this.#silence);
    this.#silence = setTimeout(() => {
      this.#clear();
    }, SILENCE);
  }

  #clear(): void {
    clearTimeout(this.#silence);
    this.#lines = [];
    this.#tell({ turns: [] });
  }

  #read(store: Shared): void {
    const isStopped = fieldOf(store.getAll()?.['everyone'], 'off') === true;
    if (isStopped !== this.state.now().isStopped) {
      this.#tell({ isStopped });
      if (isStopped) {
        this.#clear();
      }
    }
  }
}
