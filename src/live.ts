// The AI link: while it is on, the editor follows the MCP server running on this machine. A change an AI client
// makes through the server shows here as it is made, and what is drawn here is handed to the server, so the
// next thing the AI does starts from what is on screen. Nothing goes further than this machine.

import type { Project } from './model';

interface Host {
  /** The project as it stands. */
  project(): Project;
  /** Replace the project with one from the server. */
  load(raw: unknown): void;
  /** Call back whenever the project changes here. */
  subscribe(fn: () => void): void;
  /** An AI client has just called a tool. */
  agent(tool: string, looks: boolean): void;
}

const PORT_KEY = 'openbim-editor.live-port';
const ON_KEY = 'openbim-editor.live-on';

/** The AI link, for Settings to turn on and off and to move to another port. */
export interface LiveLink {
  readonly on: boolean;
  readonly port: number;
  set(on: boolean, port?: number): void;
}

export function startLive(host: Host, button: HTMLElement): LiveLink {
  const asked = new URLSearchParams(location.search).get('live');
  let port = Number(asked ?? localStorage.getItem(PORT_KEY) ?? 5186) || 5186;
  let base = `http://127.0.0.1:${port}`;
  let on = false;
  let timer = 0;
  /** The server's version this editor is level with; -1 before the first word from it. */
  let known = -1;
  /** The project as last agreed with the server, to tell a change made here from one just received. */
  let agreed = '';
  let sending = 0;
  let busy = false;

  const show = (state: 'off' | 'waiting' | 'live') => {
    button.dataset.state = state;
    button.setAttribute('aria-pressed', String(state !== 'off'));
    button.textContent = state === 'off' ? 'AI link: off' : state === 'waiting' ? 'AI link: waiting for the server' : 'AI link: live';
  };

  const send = async () => {
    const json = JSON.stringify(host.project());
    if (json === agreed) return;
    const response = await fetch(`${base}/project`, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: json });
    if (!response.ok) return;
    known = (await response.json()).version;
    agreed = json;
  };

  const take = async (version: number) => {
    const raw = await (await fetch(`${base}/project`)).json();
    host.load(raw);
    agreed = JSON.stringify(host.project());
    known = version;
  };

  const tick = async () => {
    if (!on || busy) return;
    busy = true;
    try {
      const state = await (await fetch(`${base}/live`)).json();
      if (state.agent && state.agent.ago < 1500) host.agent(state.agent.tool, state.agent.looks);
      if (known < 0) {
        // First word from the server: if it already holds work, show it; otherwise give it what is on screen.
        if (state.version > 0) await take(state.version);
        else await send();
      } else if (state.version !== known) {
        if (state.version < known) known = -1; // The server was restarted.
        else await take(state.version);
      }
      show('live');
    } catch {
      known = -1;
      show('waiting');
    } finally {
      busy = false;
    }
  };

  const set = (next: boolean) => {
    on = next;
    localStorage.setItem(ON_KEY, next ? '1' : '');
    window.clearInterval(timer);
    known = -1;
    agreed = '';
    if (next) {
      show('waiting');
      timer = window.setInterval(tick, 400);
      void tick();
    } else {
      show('off');
    }
  };

  // A change made here goes to the server once the hand has rested, so a drag is one message, not hundreds.
  host.subscribe(() => {
    if (!on || known < 0) return;
    window.clearTimeout(sending);
    sending = window.setTimeout(() => void send().catch(() => undefined), 300);
  });

  button.addEventListener('click', () => set(!on));
  if (asked) localStorage.setItem(PORT_KEY, String(port));
  set(asked !== null || localStorage.getItem(ON_KEY) === '1');
  return {
    get on() {
      return on;
    },
    get port() {
      return port;
    },
    set(next, at = port) {
      port = at;
      base = `http://127.0.0.1:${port}`;
      localStorage.setItem(PORT_KEY, String(port));
      set(next);
    },
  };
}
