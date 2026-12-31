import { useEffect } from 'react';
import { tell } from './bar-parts.tsx';
import type { CaptionsState } from './captions.ts';
import { type PartFacts, useHeld } from './part.ts';
import type { InRoom } from './room.ts';

/**
 * Between the picture and the bar. A screen reader is not told of each new word: whoever uses one
 * hears the room itself.
 */
export function CaptionsPart({ room }: PartFacts) {
  const { captions, texts, runsIt } = room;
  const state = useHeld(captions.state);
  const { isThere, isStopped, hasFailed } = state;
  useEffect(() => {
    if (hasFailed) {
      tell(texts.failed);
    }
  }, [hasFailed, texts]);
  if (!isThere || (isStopped && !runsIt)) {
    return null;
  }
  return (
    <div className="strip captions">
      {state.isOn && !isStopped && <Words state={state} />}
      <Buttons room={room} state={state} />
      <span role="status" className="unseen">
        {hasFailed && texts.failed}
      </span>
    </div>
  );
}

function Words({ state: { turns } }: { state: CaptionsState }) {
  return (
    <div className="words">
      {turns.map(({ name, text }, at) => (
        // They only ever grow at the end, and go all at once.
        <p key={at}>
          {name !== '' && <strong>{name}: </strong>}
          {text}
        </p>
      ))}
    </div>
  );
}

function Buttons({ room, state }: { room: InRoom; state: CaptionsState }) {
  const { captions, texts, runsIt } = room;
  const { isOn, isStopped } = state;
  return (
    <div className="row">
      {isOn && !isStopped && <span className="note">{texts.captionsNote}</span>}
      {!isStopped && (
        <button type="button" className="link" onClick={captions.toggle}>
          {isOn ? texts.captionsHide : texts.captionsShow}
        </button>
      )}
      {runsIt && (
        <button type="button" className="link" onClick={() => void captions.toggleForAll()}>
          {isStopped ? texts.captionsStart : texts.captionsStop}
        </button>
      )}
    </div>
  );
}
