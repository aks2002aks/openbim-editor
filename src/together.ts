/**
 * A project of the server, open here and perhaps elsewhere too.
 *
 * What is changed here goes to the server a moment later, element by element, and what others change comes in
 * the same way. The server puts everything in one order and says no to a change of an element somebody else
 * is working on; the change is then put back here. Undo takes back only what was done in this window.
 */

import type { Store } from './model';
import type { PlanView } from './plan';
import { colourOf, get, post, server, ServerError, type ProjectDetails, type Role } from './server';

export interface Person {
  conn: string;
  email: string;
  name: string;
  role: Role;
  level: string;
  selection: string[];
}
type Holds = Record<string, { email: string; pinned: boolean }>;
export interface Request {
  id: string;
  email: string;
  name: string;
}

type Event_ =
  | { t: 'hello'; conn: string; rev: number; role: Role; live: boolean; pen: string | null; holds: Holds; people: Person[]; project: unknown; agent?: { by: string; tool: string; looks: boolean; ago: number } | null }
  | { t: 'people'; people: Person[]; live: boolean; pen: string | null; holds: Holds }
  | { t: 'patch'; rev: number; conn: string | null; email: string; by: string; patch: unknown }
  | { t: 'mode'; live: boolean; by: string }
  | { t: 'pointer'; conn: string; level: string; x: number; y: number }
  | { t: 'ask'; id: string; email: string; name: string }
  | { t: 'answer'; id: string; name: string; yes: boolean }
  | { t: 'agent'; by: string; tool: string; looks: boolean; gone?: false }
  | { t: 'agent'; gone: true }
  | { t: 'shapes' }
  | { t: 'gone' };

export class Together {
  /** The project open from the server; null when the one on screen is only in this browser. */
  project: { id: string; name: string } | null = null;
  role: Role = 'view';
  live = false;
  pen: string | null = null;
  people: Person[] = [];
  holds: Holds = {};
  conn = '';
  connected = false;
  /** Elements others have asked for. */
  requests: Request[] = [];

  /** Fetch and show the exact shapes kept with a project: those of the file it was imported from. */
  onShapes: (id: string) => Promise<void> = async () => {};

  /** Called when a project has just been opened, shapes and all. */
  onOpened: () => void = () => {};

  /** Called when an AI client has taken up a tool on this project. */
  onAgent: (tool: string, looks: boolean, by: string, ago?: number) => void = () => {};
  /** Called when the server is there again after the line was down. */
  onBack: () => void = () => {};
  /** Called when no AI client is on this project any more, or the project is left. */
  onAgentGone: () => void = () => {};

  /** How what was changed here stands with the server; null when no project of it is open to change. */
  saving: 'saving' | 'saved' | 'away' | null = null;
  onSaving: () => void = () => {};
  private mark(state: Together['saving']): void {
    if (state === this.saving) return;
    this.saving = state;
    this.onSaving();
  }

  private source: EventSource | null = null;
  private waiting: Event_[] = [];
  private sending = 0;
  private inFlight = '';
  private seen = '';
  private seenTimer = 0;
  private pointed = 0;
  private opening = false;
  private listeners = new Set<() => void>();
  private pointers = new Map<string, { level: string; x: number; y: number; at: number }>();
  private layer: HTMLElement;

  constructor(
    private store: Store,
    private plan: PlanView,
    canvas: HTMLElement,
    private say: (message: string, isError?: boolean) => void,
    /** Called when the sign-in has ended. */
    private onSignedOut: () => void,
  ) {
    this.layer = document.createElement('div');
    this.layer.className = 'people-layer';
    canvas.parentElement?.append(this.layer);
    store.subscribe(() => {
      if (!this.project) return;
      this.later();
      this.whereabouts();
    });
    store.onReplaced = () => {
      if (!this.opening && this.project) this.leave(`"${this.project.name}" stays on the server. What is open now is only in this browser until you press Save.`);
    };
    plan.onDrawn = () => this.show();
    window.setInterval(() => this.show(), 2000);
    // Leaving the page with something not sent yet is worth a question.
    window.addEventListener('beforeunload', (e) => {
      if (this.project && this.canEdit && (this.inFlight || store.localChanges())) e.preventDefault();
    });
    // A window that closes or loads afresh says so, so that its turn to edit is free at once for the next one.
    window.addEventListener('pagehide', () => {
      if (!this.project || !this.conn) return;
      void fetch(`/api/live/${this.project.id}/bye`, { method: 'POST', keepalive: true, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ conn: this.conn }), credentials: 'same-origin' }).catch(() => {});
    });
  }

  subscribe(fn: () => void): void {
    this.listeners.add(fn);
  }
  private tell(): void {
    this.store.readOnly = this.project ? this.whyNot() : null;
    for (const fn of this.listeners) fn();
  }

  get me(): string {
    return server()?.me?.email ?? '';
  }
  get canEdit(): boolean {
    return this.role !== 'view' && this.connected && (this.live || this.pen === this.conn);
  }
  /** Why nothing can be changed here now; null when it can. */
  whyNot(): string | null {
    if (this.role === 'view') return 'You can view this project but not change it. Ask its owner to let you edit it.';
    // What is done while the line is down is sent when it is back, so it is not stopped here.
    if (this.live || this.pen === this.conn || !this.connected) return null;
    const who = this.people.find((p) => p.conn === this.pen);
    return `${!who ? 'Somebody' : who.email === this.me ? 'Another window of yours' : who.name} is editing this project. Press Start collaboration to work on it together.`;
  }

  /** Who else is working on an element, by name; null if nobody is. */
  heldBy(id: string): string | null {
    if (!this.project || !this.live) return null;
    const set = this.store.project.worksetOf?.[id];
    const hold = [this.holds[`element:${id}`], set ? this.holds[`workset:${set}`] : undefined].find((h) => h && h.email !== this.me);
    return hold ? this.nameOf(hold.email) : null;
  }
  nameOf(email: string): string {
    return this.people.find((p) => p.email === email)?.name ?? email.split('@')[0];
  }

  /** Open a project of the server. Resolves when it is on screen. */
  async open(id: string): Promise<void> {
    // Asked for first, so that one that cannot be opened leaves this one alone.
    const details = await get<ProjectDetails>(`projects/${id}`);
    if (this.project) this.leave();
    this.project = { id, name: details.name };
    this.role = details.role;
    history.replaceState(null, '', `${location.pathname}?project=${id}`);
    await new Promise<void>((done) => this.follow(done));
    await this.onShapes(id);
    this.onOpened();
    this.plan.fit();
  }

  /** Stop following the project. What is on screen stays, as a copy in this browser. */
  leave(message = ''): void {
    this.source?.close();
    this.source = null;
    this.project = null;
    this.connected = this.live = false;
    this.people = [];
    this.holds = {};
    this.requests = [];
    this.waiting = [];
    this.inFlight = this.seen = this.known = '';
    this.pointers.clear();
    window.clearTimeout(this.sending);
    this.onAgentGone();
    this.mark(null);
    this.store.unshare();
    this.store.keepHere = true;
    history.replaceState(null, '', location.pathname);
    this.show();
    this.tell();
    if (message) this.say(message);
  }

  private follow(done?: () => void): void {
    const id = this.project?.id;
    if (!id) return;
    const source = new EventSource(`/api/live/${id}`);
    this.source = source;
    source.onmessage = (e) => {
      const event = JSON.parse(e.data) as Event_;
      // While something is being dragged, what others do waits, so that it does not move under the pointer.
      if (this.store.isDragging && event.t !== 'pointer') this.waiting.push(event);
      else {
        this.catchUp();
        this.hear(event);
      }
      if (event.t === 'hello') done?.();
    };
    source.onerror = () => {
      this.connected = false;
      this.inFlight = '';
      this.later(); // to say so if something is not sent
      this.tell();
      if (source.readyState !== EventSource.CLOSED || this.source !== source) return;
      // The server said no, or is away: find out which.
      window.setTimeout(async () => {
        if (this.source !== source) return;
        try {
          await get(`projects/${id}`);
        } catch (err) {
          const status = (err as ServerError).status;
          if (status === 401 || status === 403) return this.onSignedOut();
          if (status === 404) return this.leave('You can no longer open this project. What is on screen is a copy in this browser.');
        }
        if (this.source === source) this.follow(done);
      }, 3000);
    };
  }

  /** Deal with what came while something was being dragged. */
  catchUp(): void {
    if (this.store.isDragging) return;
    for (const event of this.waiting.splice(0)) this.hear(event);
  }

  private hear(event: Event_): void {
    if (!this.project) return;
    switch (event.t) {
      case 'hello': {
        const first = this.known !== this.project.id;
        if (event.agent) this.onAgent(event.agent.tool, event.agent.looks, event.agent.by, event.agent.ago);
        else if (first) this.onAgentGone();
        Object.assign(this, { conn: event.conn, role: event.role, live: event.live, pen: event.pen, people: event.people, holds: event.holds, connected: true, inFlight: '', seen: '' });
        if (first) {
          this.opening = true;
          this.store.readOnly = null;
          this.store.keepHere = false;
          this.store.loadShared(event.project);
          this.opening = false;
          this.known = this.project.id;
        } else {
          this.store.catchUp(event.project);
          this.onBack();
        }
        this.tell();
        this.store.acceptHeld();
        this.later();
        this.whereabouts();
        break;
      }
      case 'people':
        Object.assign(this, { people: event.people, live: event.live, pen: event.pen, holds: event.holds });
        this.role = event.people.find((p) => p.conn === this.conn)?.role ?? this.role;
        this.requests = this.requests.filter((r) => this.holds[`element:${r.id}`]?.email === this.me || this.holds[`workset:${this.store.project.worksetOf?.[r.id] ?? ''}`]?.email === this.me);
        for (const c of [...this.pointers.keys()]) if (!event.people.some((p) => p.conn === c)) this.pointers.delete(c);
        this.store.acceptHeld();
        this.tell();
        this.show();
        break;
      case 'patch': {
        const own = event.conn === this.conn && this.conn !== '';
        try {
          this.store.accept(event.patch, own);
        } catch {
          // Something is not as the server has it: take everything afresh.
          this.known = '';
          this.source?.close();
          this.follow();
          return;
        }
        if (own) {
          const sent = this.inFlight;
          this.inFlight = '';
          // The very same change still outstanding would go round for ever: the server's word stands.
          if (sent && this.store.localChanges() === sent) this.store.giveWay();
          this.later();
        }
        if (this.store.project.name !== this.project.name) {
          this.project.name = this.store.project.name;
          this.tell();
        }
        break;
      }
      case 'mode':
        this.say(event.live ? `${event.by} started collaboration: everyone who can edit now works on the project together.` : `${event.by} stopped collaboration: one person edits at a time.`);
        break;
      case 'pointer':
        this.pointers.set(event.conn, { level: event.level, x: event.x, y: event.y, at: Date.now() });
        this.show();
        break;
      case 'ask':
        if (!this.requests.some((r) => r.id === event.id && r.email === event.email)) this.requests.push({ id: event.id, email: event.email, name: event.name });
        this.say(`${event.name} asks for ${this.label(event.id)}, which you are working on. Answer in Collaborate.`);
        this.tell();
        break;
      case 'answer':
        this.say(event.yes ? `${event.name} let you have ${this.label(event.id)}.` : `${event.name} still needs ${this.label(event.id)}.`, !event.yes);
        break;
      case 'agent':
        if (event.gone) this.onAgentGone();
        else this.onAgent(event.tool, event.looks, event.by);
        break;
      case 'shapes':
        void this.onShapes(this.project.id);
        break;
      case 'gone':
        this.leave('This project is no longer shared with you. What is on screen is a copy in this browser.');
        break;
    }
  }
  /** The project this window has a copy of to measure against, across a lost connection. */
  private known = '';

  label(id: string): string {
    const found = this.store.find(id);
    return (found && this.store.label(found)) ?? 'an element';
  }

  /** Send what was changed here, once the hand has rested. */
  private later(): void {
    window.clearTimeout(this.sending);
    this.sending = window.setTimeout(() => void this.send(), 150);
  }

  private async send(): Promise<void> {
    if (!this.project || this.inFlight) return;
    if (!this.connected) {
      if (this.role !== 'view' && this.store.localChanges()) this.mark('away');
      return;
    }
    if (this.store.isDragging) return this.later();
    this.catchUp();
    const patch = this.store.localChanges();
    if (!patch) return this.mark(this.role === 'view' ? null : 'saved');
    const why = this.whyNot();
    if (why) {
      this.store.giveWay();
      return this.say(why, true);
    }
    this.inFlight = patch;
    this.mark('saving');
    try {
      await this.call('change', { patch: JSON.parse(patch) });
    } catch (err) {
      const { status, message } = err as ServerError;
      this.inFlight = '';
      // Not reached: it is kept, and goes once the line is back.
      if (status === 0 || status === 410 || status >= 500) return this.mark('away');
      if (status === 401) return this.onSignedOut();
      this.store.giveWay();
      this.mark('saved');
      this.say(message, true);
    }
  }

  /** Send what is outstanding now. Resolves once the server has everything; throws when it cannot. */
  async flush(): Promise<void> {
    for (let i = 0; i < 100; i++) {
      if (!this.project) return;
      const why = this.whyNot();
      if (why) throw new Error(why);
      if (!this.inFlight && !this.store.localChanges()) return;
      if (!this.inFlight && this.connected) await this.send();
      await new Promise((r) => window.setTimeout(r, 100));
    }
    throw new Error('The server cannot be reached. Your changes are kept here and are sent as soon as it answers; keep this page open.');
  }

  private call(what: string, body: Record<string, unknown>): Promise<unknown> {
    return post(`live/${this.project?.id}/${what}`, { conn: this.conn, ...body });
  }

  /** Tell the others which level is looked at and what is selected here. */
  private whereabouts(): void {
    const now = JSON.stringify([this.store.activeLevelId, this.store.selectedIds()]);
    if (now === this.seen || !this.connected) return;
    this.seen = now;
    window.clearTimeout(this.seenTimer);
    this.seenTimer = window.setTimeout(() => {
      if (this.project && this.connected) void this.call('at', { level: this.store.activeLevelId, selection: this.store.selectedIds() }).catch(() => undefined);
    }, 200);
  }

  /** Tell the others where the pointer is. */
  pointer(x: number, y: number): void {
    if (!this.connected || this.people.length < 2 || Date.now() - this.pointed < 120) return;
    this.pointed = Date.now();
    void this.call('at', { level: this.store.activeLevelId, x, y }).catch(() => undefined);
  }

  // ---- what people do -------------------------------------------------------

  setLive = (on: boolean): Promise<unknown> => this.call('mode', { on });
  givePen = (to: string): Promise<unknown> => this.call('pen', { to });
  checkOut = (take: string[], give: string[] = []): Promise<unknown> => this.call('check-out', { take, give });
  askFor = (id: string): Promise<unknown> => this.call('ask', { id });
  async answer(request: Request, yes: boolean): Promise<void> {
    // What was done to it here goes first, so that it is in what the other person gets.
    if (yes) await this.send();
    await this.call('answer', { id: request.id, to: request.email, yes });
    this.requests = this.requests.filter((r) => r !== request);
    this.tell();
  }

  // ---- the others, over the plan --------------------------------------------

  /** Show where the others point and what they have selected, over the plan. */
  private show(): void {
    if (!this.project || this.people.length < 2) {
      if (this.layer.childElementCount) this.layer.replaceChildren();
      return;
    }
    const level = this.store.activeLevelId;
    const nodes: Node[] = [];
    const chip = (kind: string, at: { x: number; y: number }, text: string, colour: string) => {
      const node = document.createElement('div');
      node.className = kind;
      node.style.transform = `translate(${Math.round(at.x)}px, ${Math.round(at.y)}px)`;
      node.style.setProperty('--who', colour);
      const name = document.createElement('span');
      name.textContent = text;
      node.append(name);
      nodes.push(node);
    };
    for (const person of this.people) {
      if (person.conn === this.conn) continue;
      const colour = colourOf(person.email);
      if (person.level === level) {
        for (const id of person.selection.slice(0, 20)) {
          const found = this.store.find(id);
          const at = found && this.store.anchor(found);
          if (at) chip('person-has', this.plan.screenAt(at), person.name, colour);
        }
      }
      const p = this.pointers.get(person.conn);
      if (p && p.level === level && Date.now() - p.at < 15_000) chip('person-at', this.plan.screenAt(p), person.name, colour);
    }
    this.layer.replaceChildren(...nodes);
  }
}
