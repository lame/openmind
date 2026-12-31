import type { FC } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { BackgroundPart } from './background-part.tsx';
import { CameraToggle, HandToggle, MicrophoneToggle } from './bar-parts.tsx';
import { CaptionsPart } from './captions-part.tsx';
import { HandsPart } from './hands-part.tsx';
import { held } from './held.ts';
import { InvitePart } from './invite-part.tsx';
import { OWN } from './layout.ts';
import { PART_STYLE } from './part-style.ts';
import { type PartFacts, useHeld } from './part.ts';
import type { InRoom } from './room.ts';

/** The kit makes our elements by their names, so they find the room they belong to here. */
const current = held<InRoom | null>(null);

function InCurrentRoom({ Part, ...facts }: Omit<PartFacts, 'room'> & { Part: FC<PartFacts> }) {
  const room = useHeld(current);
  return room === null ? null : (
    <>
      <style>{PART_STYLE}</style>
      <Part room={room} {...facts} />
    </>
  );
}

function elementOf(Part: FC<PartFacts>, isInBar: boolean) {
  return class extends HTMLElement {
    static readonly observedAttributes = ['size'];
    #root: Root | undefined;
    #size: string | undefined;

    get size(): string | undefined {
      return this.#size ?? this.getAttribute('size') ?? undefined;
    }
    /** The kit gives it as a property or as an attribute. */
    set size(next: string | undefined) {
      this.#size = next;
      this.#draw();
    }
    attributeChangedCallback() {
      this.#draw();
    }
    connectedCallback() {
      this.toggleAttribute('data-in-bar', isInBar);
      const shadow = this.shadowRoot ?? this.attachShadow({ mode: 'open' });
      // A new one each time: the root from before may not be gone yet when the kit only moved it.
      const place = document.createElement('div');
      place.className = 'place';
      shadow.replaceChildren(place);
      this.#root = createRoot(place);
      this.#draw();
    }
    disconnectedCallback() {
      const root = this.#root;
      this.#root = undefined;
      // The kit may take it away while React draws.
      queueMicrotask(() => root?.unmount());
    }
    #draw() {
      this.#root?.render(<InCurrentRoom Part={Part} host={this} size={this.size} />);
    }
  };
}

const PARTS: readonly (readonly [name: string, Part: FC<PartFacts>, isInBar: boolean])[] = [
  [OWN.microphone, MicrophoneToggle, true],
  [OWN.camera, CameraToggle, true],
  [OWN.hand, HandToggle, true],
  [OWN.hands, HandsPart, false],
  [OWN.invite, InvitePart, false],
  [OWN.captions, CaptionsPart, false],
  [OWN.background, BackgroundPart, true],
];

/** Makes our own elements known, and has them draw this room. */
export function drawIn(room: InRoom): void {
  current.tell(room);
  for (const [name, Part, isInBar] of PARTS) {
    if (customElements.get(name) === undefined) {
      customElements.define(name, elementOf(Part, isInBar));
    }
  }
}
