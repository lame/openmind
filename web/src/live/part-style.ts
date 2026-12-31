/**
 * Dark as the room of the kit is, whatever the reader likes elsewhere.
 *
 * Our own elements stand inside of those of the kit, where no style sheet of the page reaches them.
 * So each brings this along. The headers of this one page allow it.
 */
export const PART_STYLE = `
:host { display: block; flex: none; font-family: system-ui, sans-serif; font-size: 0.9rem; line-height: 1.4; }
:host([data-in-bar]) { display: inline-flex; height: 100%; }
.place { display: contents; }
[hidden] { display: none !important; }
.strip { box-sizing: border-box; padding: 0.4rem max(1rem, env(safe-area-inset-right, 0px)) 0.4rem max(1rem, env(safe-area-inset-left, 0px)); text-align: center; background: #17191c; color: #eceae6; }
.unseen { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; border: 0; }
h2 { margin: 0 0 0.25rem; font-size: 0.9rem; }
p { margin: 0.15rem 0 0.4rem; }
label { display: block; font-weight: 600; }
button { box-sizing: border-box; min-width: 44px; min-height: 44px; padding: 0.25rem 1rem; border: 1px solid #8cc7bf; border-radius: 0.5rem; background: #23272d; color: #eceae6; font: inherit; cursor: pointer; }
button:focus-visible, input:focus-visible { outline: 3px solid #8cc7bf; outline-offset: 2px; }
button:disabled { cursor: progress; opacity: 0.6; }
.link { border: 0; background: none; padding: 0.25rem 0.5rem; text-decoration: underline; }
.said { font-weight: 600; }
.said:empty { display: none; }
.row { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 0.4rem; }
ol { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.4rem; max-height: calc(2 * 44px + 0.4rem); margin: 0; padding: 0; overflow-y: auto; list-style: none; }
.invite { max-width: 40rem; margin: 0 auto 0.4rem; text-align: left; }
.invite form { margin-top: 0.75rem; }
.invite input { box-sizing: border-box; flex: 1 1 14rem; min-width: 0; min-height: 44px; padding: 0.25rem 0.75rem; border: 1px solid #a9b0b8; border-radius: 0.5rem; background: #23272d; color: inherit; font: inherit; font-size: 1rem; text-overflow: ellipsis; }
.captions { padding-block: 0.4rem 0; border-top: 1px solid #363b41; }
.words { display: flex; flex-direction: column; justify-content: flex-end; max-width: 46rem; height: 2.8em; margin: 0 auto; overflow: hidden; font-size: clamp(1rem, 0.9rem + 0.4vw, 1.25rem); overflow-wrap: anywhere; }
.words p { flex: none; margin: 0; }
.note { font-size: 0.75rem; }
@media (orientation: landscape) and (max-height: 30rem) {
  .captions { display: flex; align-items: center; justify-content: center; column-gap: 1rem; padding-block: 0.2rem; }
  .words { flex: 1 1 0; min-width: 0; }
  .captions .row { flex: 0 1 auto; }
}
.open { display: inline-flex; align-items: center; justify-content: center; padding: 0; border-color: transparent; background: transparent; color: inherit; }
.panel { position: fixed; inset: 3.25rem 0.5rem auto auto; z-index: 60; box-sizing: border-box; width: min(22rem, calc(100vw - 1rem)); max-height: calc(100dvh - 4rem); margin: 0; padding: 1rem; overflow-y: auto; border: 1px solid #363b41; border-radius: 0.75rem; background: #17191c; color: #eceae6; }
.choices { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem; margin-bottom: 0.75rem; }
.choices button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.35rem; min-height: 6rem; padding: 0.35rem; }
.choices button[aria-pressed="true"] { outline: 3px solid #8cc7bf; font-weight: 600; }
.choices img { width: 100%; aspect-ratio: 16 / 9; border-radius: 0.3rem; object-fit: cover; }
`;
