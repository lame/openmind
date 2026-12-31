// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { StandInMeeting } from '../testing/live-kit.ts';
import { hideEmptyPins, withoutPins } from './pins.ts';

const soon = () => new Promise((resolve) => setTimeout(resolve, 0));

it('shows the row of pinned messages only while there is one', async () => {
  const meeting = new StandInMeeting();
  hideEmptyPins(meeting, () => new Date(1));
  class Row extends HTMLElement {
    connectedCallback() {
      this.attachShadow({ mode: 'open' });
    }
  }
  customElements.define('rtk-pinned-message-selector', Row);
  await soon();
  const row = document.createElement('rtk-pinned-message-selector');
  document.body.append(row);
  await vi.waitFor(() => {
    expect(row.style.display).toBe('none');
  });
  expect(row.shadowRoot).not.toBeNull();
  vi.spyOn(meeting.chat, 'fetchPinnedMessages').mockResolvedValue(['one']);
  meeting.chat.say('pinMessage');
  await vi.waitFor(() => {
    expect(row.style.display).toBe('');
  });
});

it('leaves a guest every action on a message but the pin', async () => {
  const given: unknown[] = [];
  class View extends HTMLElement {
    set actions(all: unknown) {
      given.push(all);
    }
  }
  withoutPins(new StandInMeeting());
  customElements.define('rtk-message-view', View);
  await soon();
  const view = document.createElement('rtk-message-view');
  Object.assign(view, { actions: [{ id: 'reply' }, { id: 'pin_message' }] });
  expect(given).toEqual([[{ id: 'reply' }]]);
});
