import { type PartFacts, useHeld } from './part.ts';

/** Who wants to speak, for whoever runs the room. A press lowers that hand. */
export function HandsPart({ room: { hands, texts } }: PartFacts) {
  const up = useHeld(hands.up);
  return up.length === 0 ? null : (
    <section className="strip" aria-label={texts.hands}>
      <h2>{texts.hands}</h2>
      <ol>
        {up.map(({ id, name }) => (
          <li key={id}>
            <button
              type="button"
              aria-label={texts.lowerHandOf(name || texts.noName)}
              onClick={() => {
                hands.lower(id);
              }}
            >
              {name || texts.noName}
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
