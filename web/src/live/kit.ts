/**
 * The parts of the meeting kit of Cloudflare Realtime that we use, in our words. The kit itself is a
 * file that the page loads when a room opens, so only this and `kit-files.ts` know it.
 */

export interface Speaks {
  on(event: string, hear: (said: unknown) => void): unknown;
  removeListener(event: string, hear: (said: unknown) => void): unknown;
}

export type MediaKind = 'audio' | 'video';

export interface Someone {
  /** Of this visit. The same person has another one when they come back. */
  readonly id: string;
  /** Of the person, given by our server. */
  readonly userId?: string | undefined;
  readonly name?: string | undefined;
  readonly presetName?: string | undefined;
}

export interface Own extends Someone, Speaks {
  readonly roomJoined: boolean;
  readonly audioEnabled: boolean;
  readonly videoEnabled: boolean;
  readonly mediaPermissions?: Readonly<Partial<Record<MediaKind, string>>>;
  readonly permissions: {
    readonly canProduceVideo?: string;
    readonly kickParticipant?: boolean;
  };
  enableAudio(): Promise<unknown>;
  disableAudio(): Promise<unknown>;
  enableVideo(): Promise<unknown>;
  disableVideo(): Promise<unknown>;
  pin(): Promise<unknown>;
  addVideoMiddleware(change: unknown): Promise<Answered | undefined>;
  removeVideoMiddleware(change: unknown): Promise<Answered | undefined>;
}

export interface Answered {
  readonly success?: boolean;
  readonly message?: string;
}

export interface Stage extends Speaks {
  readonly status: string | undefined;
  getAccessRequests(): Promise<unknown>;
  grantAccess(userIds: readonly string[]): Promise<unknown>;
  requestAccess(): Promise<unknown>;
  cancelRequestAccess(): Promise<unknown>;
  join(): Promise<unknown>;
  leave(): Promise<unknown>;
}

/** What everyone in the room shares, by name. */
export interface Shared {
  getAll(): Readonly<Record<string, unknown>> | null | undefined;
  set(name: string, value: unknown, tellOthers: boolean, tellUs: boolean): Promise<unknown>;
  subscribe(name: string, hear: () => void): unknown;
}

export interface Meeting {
  readonly self: Own;
  readonly participants: { readonly joined: Speaks & { toArray(): readonly Someone[] } };
  readonly stage: Stage;
  readonly stores: { create(name: string): Promise<Shared> };
  readonly chat: Speaks & {
    pin(...what: readonly unknown[]): Promise<unknown>;
    unpin(...what: readonly unknown[]): Promise<unknown>;
    fetchPinnedMessages(ask: {
      timestamp: number;
      limit: number;
      direction: 'before';
    }): Promise<readonly unknown[]>;
  };
  /** Not there before someone is in the room. */
  readonly ai?: { on(event: string, hear: (said: unknown) => void): unknown } | undefined;
  join(): Promise<unknown>;
  leave(): Promise<unknown>;
}

/** Which of its elements stands where. Its names are the kit's. */
export interface Layout {
  readonly root: Readonly<Record<string, unknown>>;
  readonly styles?: Readonly<Record<string, unknown>> | undefined;
  readonly config?: Readonly<Record<string, unknown>> | undefined;
  readonly designTokens?: Readonly<Record<string, unknown>> | undefined;
}

export interface OpenAsk {
  readonly authToken: string;
  readonly defaults?: { readonly audio: boolean; readonly video: boolean };
  readonly overrides?: { readonly simulcastConfig: { readonly encodings: readonly object[] } };
}

export interface Kit {
  open(ask: OpenAsk): Promise<Meeting>;
  layout(): Layout;
  /** Its words, with ours in place of some. */
  words(own: Readonly<Record<string, string>>): (name: string) => string;
}

/** Changes a picture before it is sent. */
export interface Changer {
  createStaticBackgroundVideoMiddleware(picture: string): Promise<unknown>;
  createBackgroundBlurVideoMiddleware(strength: number): Promise<unknown>;
}

/** What can put something behind a person. It is a file of its own. */
export interface Backdrop {
  isSupported(): boolean;
  init(ask: { readonly meeting: Meeting }): Promise<Changer>;
}

/** Someone's text of an event, or nothing. */
export function textOf(said: unknown, name: string): string {
  const value: unknown = fieldOf(said, name);
  return typeof value === 'string' ? value : '';
}

export const fieldOf = (said: unknown, name: string): unknown =>
  typeof said === 'object' && said !== null ? Reflect.get(said, name) : undefined;
