import { useId, useRef } from 'react';
import { type Backgrounds, BACKGROUNDS, type BackgroundState, pictureOf } from './background.ts';
import { type PartFacts, useHeld } from './part.ts';
import type { InRoom } from './room.ts';

export function BackgroundPart({ room: { backgrounds, texts } }: PartFacts) {
  return backgrounds === undefined ? null : (
    <OfThisBrowser backgrounds={backgrounds} texts={texts} />
  );
}

type Facts = Pick<InRoom, 'texts'> & { readonly backgrounds: Backgrounds };

/** The button is only there where the browser can do it. */
function OfThisBrowser({ backgrounds, texts }: Facts) {
  const state = useHeld(backgrounds.state);
  const panel = useRef<HTMLDialogElement>(null);
  const title = useId();
  return !state.isThere ? null : (
    <>
      <button
        type="button"
        className="open"
        aria-label={texts.background}
        title={texts.background}
        onClick={() => {
          panel.current?.showModal();
        }}
      >
        <svg
          viewBox="0 0 24 24"
          width="22"
          height="22"
          aria-hidden="true"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <circle cx="12" cy="10.5" r="2.75" />
          <path d="M6.5 20c.6-3.2 2.7-4.9 5.5-4.9s4.9 1.7 5.5 4.9" />
        </svg>
      </button>
      <dialog ref={panel} className="panel" closedby="any" aria-labelledby={title}>
        <h2 id={title}>{texts.backgroundTitle}</h2>
        <p>{texts.backgroundNote}</p>
        <Choices backgrounds={backgrounds} texts={texts} state={state} />
        <p role="status" className="said">
          {saidOf(state, texts)}
        </p>
        <form method="dialog">
          <button>{texts.backgroundClose}</button>
        </form>
      </dialog>
    </>
  );
}

const saidOf = (
  { isBusy, hasFailed, chosen }: BackgroundState,
  texts: InRoom['texts'],
): string | undefined => {
  if (isBusy) {
    return texts.backgroundWorking;
  }
  if (!hasFailed) {
    return undefined;
  }
  return chosen === 'none' ? texts.backgroundFailedNone : texts.backgroundFailed;
};

function Choices({
  backgrounds,
  texts,
  state: { chosen, isBusy },
}: Facts & { readonly state: BackgroundState }) {
  return (
    <div className="choices">
      {BACKGROUNDS.map((one) => (
        <button
          key={one}
          type="button"
          aria-pressed={one === chosen}
          disabled={isBusy}
          onClick={() => {
            void backgrounds.choose(one);
          }}
        >
          {pictureOf(one) !== undefined && <img src={pictureOf(one)} alt="" />}
          {texts.backgrounds[one]}
        </button>
      ))}
    </div>
  );
}
