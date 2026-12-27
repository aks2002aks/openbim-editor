/** Settings: the editor's own, the person's account, the organisation, the MCP server, and connecting an AI client. */

import { action, copyButton, mailboxFields, openSetup } from './account';
import { dialog, el, field, select } from './dialogs';
import type { Store } from './model';
import { ago, get, post, refreshStatus, remove, server, type ProjectRow } from './server';
import { setTheme, theme, type Theme } from './theme';
import type { Together } from './together';
import { currentUnit, UNIT_NAMES } from './units';

const note = (textContent: string): HTMLElement => el('p', { class: 'note', textContent });
const heading = (textContent: string): HTMLElement => el('h4', { textContent });

interface Admin {
  organisation: { name: string; domains: string[]; url: string; mailbox: { host: string; port: number; security: string; address: string; username: string } } | null;
  people: { email: string; name: string; admin: boolean; blocked: boolean; admitted: boolean; seen: number; projects: number }[];
}
interface KeyRow {
  id: string;
  email: string;
  person: string;
  name: string;
  made: number;
  until: number | null;
  used: number;
  write: boolean;
  projectName: string | null;
  project: string | null;
}

export type Tab = 'general' | 'account' | 'organisation' | 'people' | 'mcp' | 'connect' | 'keys';

export function openSettings(store: Store, together: Together, signOut: (everywhere: boolean) => Promise<void>, start: Tab = 'general'): void {
  const { box, body, foot } = dialog('Settings', true);
  box.classList.add('settings');
  const state = server();
  const admin = !!state?.me?.admin;
  const tabs: [Tab, string][] = [
    ['general', 'General'],
    ...(state?.mode === 'organisation' ? ([['account', 'Account']] as [Tab, string][]) : []),
    ...(admin ? ([['organisation', 'Organisation']] as [Tab, string][]) : []),
    ...(admin && state?.mode === 'organisation' ? ([['people', 'People']] as [Tab, string][]) : []),
    ['mcp', 'MCP server'],
    ['connect', 'Connect AI'],
    ...(state?.me ? ([['keys', 'Access keys']] as [Tab, string][]) : []),
  ];
  const nav = el('div', { class: 'settings-tabs' });
  nav.setAttribute('role', 'tablist');
  const page = el('div', { class: 'settings-page' });
  body.append(nav, page);
  const run = (text: string, go: () => Promise<string | void>, main = false) => action(foot, text, go, main);
  const failed = (err: unknown) => page.replaceChildren(note((err as Error).message));

  const pages: Record<Tab, () => void | Promise<void>> = {
    general: () => {
      const units = document.getElementById('units') as HTMLSelectElement | null;
      page.replaceChildren(
        heading('Appearance'),
        field('Colours', select([['light', 'Light'], ['dark', 'Dark'], ['auto', 'As this computer is set']], theme(), (v) => setTheme(v as Theme))),
        note('Sheets, prints and exports stay white like paper.'),
        heading('Units'),
        field('Lengths', select(UNIT_NAMES, currentUnit(), (v) => {
          if (!units) return;
          units.value = v;
          units.dispatchEvent(new Event('change', { bubbles: true }));
        })),
        note('How lengths are typed and shown in this browser. The model itself is always in metres.'),
        heading('Where projects are kept'),
        note(!state ? 'Only in this browser and in the files you save. Start the organisation server (npm run server) to keep projects on it and share them.' : state.mode === 'individual' ? 'On this computer, by the server you started. Nobody else can open them.' : `On ${state.organisation}'s server, for the people they are shared with.`),
      );
    },

    account: () => {
      const name = el('input', { value: state?.me?.name ?? '' });
      page.replaceChildren(
        field('Email', el('input', { value: state?.me?.email ?? '', readOnly: true })),
        field('Name', name),
        el('div', { class: 'row end' }, run('Save', async () => {
          await post('me', { name: name.value });
          await refreshStatus();
          return 'Saved. Others see it the next time you open a project.';
        }, true)),
        heading('Signed in'),
        note('You stay signed in on this browser for 30 days after you last used it.'),
        el('div', { class: 'row' }, run('Sign out', () => signOut(false)), run('Sign out everywhere', () => signOut(true))),
      );
    },

    organisation: async () => {
      if (state?.mode === 'individual') {
        page.replaceChildren(
          note('This installation is for individual use: there is no sign-in, and it answers only on this computer.'),
          note('Set up an organisation to let colleagues sign in with their work email, share projects and work on them together. Your projects stay, and become yours as its first administrator.'),
          el('div', { class: 'row' }, run('Set up an organisation', async () => {
            box.close();
            await openSetup(true);
            location.reload();
          }, true)),
        );
        return;
      }
      const { organisation: org } = await get<Admin>('admin');
      if (!org) return;
      const name = el('input', { value: org.name });
      const domains = el('input', { value: org.domains.join(', ') });
      const url = el('input', { value: org.url });
      const mailbox = mailboxFields(org.mailbox);
      page.replaceChildren(
        field('Name', name),
        field('Email domains', domains),
        note('Only people with an email at one of these domains can sign in. Taking one out signs its people out at once.'),
        field('Address of this server', url),
        el('div', { class: 'row end' }, run('Save', async () => {
          await post('admin/organisation', { name: name.value, domains: domains.value.split(/[\s,;]+/), url: url.value });
          await refreshStatus();
          return 'Saved.';
        }, true)),
        heading('No-reply mailbox'),
        note('Sign-in codes and sharing emails are sent from here. It is saved only once a test email to you has gone out through it.'),
        mailbox.node,
        el('div', { class: 'row end' }, run('Send a test and save', async () => {
          await post('admin/mailbox', mailbox.read());
          return `Saved. A test email is on its way to ${state?.me?.email}.`;
        }, true)),
      );
    },

    people: async () => {
      const { people } = await get<Admin>('admin');
      const table = el('table', {});
      table.createTHead().append(el('tr', {}, ...['Person', 'Last here', 'Projects', ''].map((textContent) => el('th', { textContent }))));
      const tbody = table.createTBody();
      for (const p of people) {
        const me = p.email === state?.me?.email;
        const change = (what: object, done: string) => async () => {
          await post('admin/person', { email: p.email, ...what });
          await pages.people();
          return done;
        };
        const buttons = el('div', { class: 'row' });
        if (!me) {
          if (!p.blocked) buttons.append(run(p.admin ? 'Not an administrator' : 'Make administrator', change({ admin: !p.admin }, 'Changed.')));
          buttons.append(run(p.blocked ? 'Let in again' : 'Block', change({ blocked: !p.blocked }, p.blocked ? `${p.email} can sign in again.` : `${p.email} is signed out and cannot sign in.`)));
          if (p.projects) buttons.append(run('Take over projects', change({ giveProjectsTo: state?.me?.email }, `The projects of ${p.email} are yours now.`)));
        }
        const rights = [p.admin ? 'administrator' : '', p.blocked ? 'blocked' : p.admitted ? '' : 'domain not allowed'].filter(Boolean).join(', ');
        tbody.append(el('tr', {}, el('td', {}, el('strong', { textContent: p.name || p.email }), el('br'), el('small', { textContent: `${p.email}${rights ? ` · ${rights}` : ''}` })), el('td', { textContent: ago(p.seen) }), el('td', { textContent: String(p.projects) }), el('td', {}, buttons)));
      }
      page.replaceChildren(note('Everyone who has signed in. Nobody has to be added: anyone with an email at one of the organisation\'s domains can sign in.'), el('div', { class: 'table' }, table));
    },

    mcp: () => {
      if (!state) return needsServer();
      const mcp = state.mcp;
      const intro = note('The MCP server lets an AI client on anyone\'s computer, such as Claude, Codex or Gemini, read and draw in their projects. Each person connects with an access key of their own, and the AI can do only what that person can.');
      if (!admin) {
        page.replaceChildren(intro, field('MCP server', el('input', { value: mcp?.enabled ? 'On' : 'Off', readOnly: true })), ...(mcp?.enabled ? [field('Address', el('input', { value: mcp.url, readOnly: true }))] : []), note('An administrator can change this.'));
        return;
      }
      const on = select([['', 'Off'], ['1', 'On']], mcp?.enabled ? '1' : '', () => undefined);
      const port = el('input', { type: 'number', min: '1024', max: '65535', value: String(mcp?.port ?? ''), placeholder: 'same as the editor' });
      const address = el('input', { value: mcp?.url ?? '', readOnly: true });
      page.replaceChildren(
        intro,
        field('MCP server', on),
        field('Port', port),
        note('Leave the port empty to serve it at the editor\'s own address. That is simplest, and it is covered by the same HTTPS.'),
        field('Address', address),
        el('div', { class: 'row end' }, copyButton(() => address.value, 'Copy address'), run('Save', async () => {
          const { url } = await post<{ url: string }>('admin/mcp', { enabled: on.value === '1', port: port.value ? Number(port.value) : null });
          await refreshStatus();
          if (state.mcp) Object.assign(state.mcp, server()?.mcp);
          address.value = url;
          if (!on.value) return 'The MCP server is off. AI clients can no longer connect.';
          return port.value && url.startsWith('https://') ? 'The MCP server is on. Its own port also has to be opened and put behind HTTPS where you host this.' : 'The MCP server is on. Go to Connect AI to connect a client.';
        }, true)),
      );
    },

    connect: () => (state ? connect() : needsServer()),

    keys: async () => {
      const everyone = admin && state?.mode === 'organisation';
      const rows = await get<KeyRow[]>(everyone ? 'admin/keys' : 'keys');
      const intro = note(`${everyone ? 'Every access key in the organisation.' : 'Every access key you have made.'} An AI client uses its key to open projects. Delete one that is not needed any more, or that somebody else may have seen: it stops working at once.`);
      const make = el('button', { type: 'button', textContent: 'Make a new key' });
      make.addEventListener('click', () => show('connect'));
      const bar = el('div', { class: 'row end' }, make);
      if (!rows.length) return page.replaceChildren(intro, note('There are no keys.'), bar);
      const day = (s: number) => new Date(s * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
      const table = el('table', {});
      table.createTHead().append(el('tr', {}, ...['Key', ...(everyone ? ['Person'] : []), 'Last used', 'Works until', ''].map((textContent) => el('th', { textContent }))));
      const tbody = table.createTBody();
      for (const k of rows.sort((a, b) => b.made - a.made)) {
        const over = !!k.until && k.until * 1000 < Date.now();
        tbody.append(
          el('tr', {},
            el('td', {}, el('strong', { textContent: k.name }), el('br'), el('small', { textContent: `obe_${k.id.slice(0, 6)}… · ${k.write ? 'read and change' : 'only read'} · ${k.project ? (k.projectName ?? 'one project') : 'all projects'} · made ${day(k.made)}` })),
            ...(everyone ? [el('td', { textContent: k.person, title: k.email })] : []),
            el('td', { textContent: ago(k.used) }),
            el('td', { textContent: !k.until ? 'you delete it' : over ? `ran out ${day(k.until)}` : day(k.until) }),
            el('td', {}, run('Delete', async () => {
              if (!window.confirm(`Delete the key "${k.name}"? The AI client that uses it can no longer connect.`)) return;
              await remove(`keys/${k.id}`);
              await pages.keys();
              return `The key "${k.name}" is deleted and no longer works.`;
            })),
          ),
        );
      }
      page.replaceChildren(intro, el('div', { class: 'table' }, table), bar);
    },
  };

  /** Commands and texts to copy, one client at a time. */
  function clients(list: [string, HTMLElement[]][]): HTMLElement {
    const area = el('div', {});
    const bar = el('div', { class: 'row pills' });
    const show = (i: number) => {
      [...bar.children].forEach((b, n) => b.setAttribute('aria-pressed', String(n === i)));
      area.replaceChildren(...list[i][1]);
    };
    list.forEach(([name], i) => {
      const b = el('button', { type: 'button', textContent: name });
      b.addEventListener('click', () => show(i));
      bar.append(b);
    });
    show(0);
    return el('div', {}, bar, area);
  }
  const code = (text: string): HTMLElement => el('div', { class: 'snippet' }, el('pre', { textContent: text }), copyButton(() => text));

  /** Tells Claude Code for good to use the connection and not the window. Run twice, it adds nothing the second time. */
  const ONLY_MCP = `mkdir -p ~/.claude && { grep -qs '^## OpenBIM Editor$' ~/.claude/CLAUDE.md || printf '\\n## OpenBIM Editor\\nWork on OpenBIM Editor projects only with the tools of the openbim MCP server. Never open the editor in a browser or drive its window; to look at a model use the view_project tool.\\n' >> ~/.claude/CLAUDE.md; }`;

  /** What to tell the AI: how the tools work and how to go about it. It carries no key. */
  const prompt = (): string => `You are connected to OpenBIM Editor, a building modelling program, through the MCP server called "openbim". Use its tools to read and change my building model.

${together.project ? `Work on the project "${together.project.name}" (id ${together.project.id}).` : 'Ask me which project to work on, after you have called list_projects.'}

How to work:
1. Call list_projects, then open_project with the project's id. Use create_project to start a new one. Projects are on the server, not in files on this computer: do not look for them there.
2. Call describe_project before you change anything. It lists the levels, walls, doors, windows, rooms and floors with their ids and positions.
3. Make the change with the tools: add_level, add_walls, add_door, add_window, add_slab (floor, roof or ceiling), add_room, add_column, add_stair, update_element, delete_elements. add_elements makes many of any kind in one step, and copy_to_levels repeats a floor.
4. Call describe_project again and check that the result is what I asked for. Use undo if it is not.

Good to know:
- Lengths are in metres. A plan position is [x, y]: x goes right, y goes down the page.
- Walls that share an end point join. To close a room, pass closed: true to add_walls.
- A door or window sits in a wall, at a distance (offset) from the wall's start to its own centre. Keep it clear of the corners.
- list_elements shows every field of one kind of element; update_element can set any of them.
- Every change is saved on the server at once and others may have the project open. If a change is refused because somebody is working on that element, leave it alone and tell me.
- Ask me before you delete anything I did not ask you to delete.

- Do all of your work with these tools. Never open the editor in a browser or drive its window: I have it open and see each change as you make it. To look at the model use view_project, for materials and furniture list_library.

Start by telling me what is in the project.`;

  async function connect(): Promise<void> {
    const mcp = state?.mcp;
    if (!mcp?.enabled) {
      page.replaceChildren(
        note('The MCP server is off, so an AI client cannot connect yet.'),
        admin
          ? el('div', { class: 'row' }, run('Turn it on', async () => {
              await post('admin/mcp', { enabled: true, port: mcp?.port ?? null });
              await refreshStatus();
              if (state) state.mcp = server()?.mcp;
              await connect();
              return 'The MCP server is on.';
            }, true))
          : note('Ask an administrator to turn it on in Settings, MCP server.'),
      );
      return;
    }
    const projects = await get<ProjectRow[]>('projects');
    let fresh = '';
    const commands = el('div', {});
    const showCommands = () => {
      const key = fresh || 'YOUR_ACCESS_KEY';
      const bearer = `Authorization: Bearer ${key}`;
      const url = mcp.url;
      commands.replaceChildren(
        note(fresh ? 'Your new key is already in these. Run the command for your client in a terminal, once.' : 'Make a key in step 1 and it is filled in here.'),
        clients([
          ['Claude Code', [code(`claude mcp add --transport http --scope user openbim ${url} --header "${bearer}"`), note('Then start claude and type /mcp to see that openbim is connected.'), note('Run this too, once. It tells Claude in every session to work on your projects through this connection only, and never to open the editor window. It adds two lines to your file ~/.claude/CLAUDE.md, and no key.'), code(ONLY_MCP)]],
          ['Codex', [note('Add this to the file ~/.codex/config.toml, then start Codex again.'), code(`[mcp_servers.openbim]\nurl = "${url}"\nhttp_headers = { "Authorization" = "Bearer ${key}" }`)]],
          ['Gemini (Antigravity)', [code(`agy mcp add --type http -H "${bearer}" openbim ${url}`), note('Then start agy and type /mcp to see that openbim is connected.')]],
          ['Other', [note('Most other clients take a block like this in their MCP settings.'), code(JSON.stringify({ mcpServers: { openbim: { type: 'http', url, headers: { Authorization: `Bearer ${key}` } } } }, null, 2))]],
        ]),
      );
    };
    const name = el('input', { placeholder: 'Claude on my laptop' });
    const write = select([['1', 'read and change'], ['', 'only read']], '1', () => undefined);
    const only = select([['', 'all projects I can open'], ...projects.map((p) => [p.id, `only ${p.name}`] as [string, string])], '', () => undefined);
    const days = select([['30', '30 days'], ['90', '90 days'], ['365', 'a year'], ['', 'until I remove it']], '90', () => undefined);
    const shown = el('div', {});
    showCommands();
    page.replaceChildren(
      note('Let the AI client on your computer work on your projects here, in three steps.'),
      heading('1. Make an access key'),
      field('Name', name),
      field('It may', write),
      field('On', only),
      field('It works for', days),
      el('div', { class: 'row end' }, run('Make key', async () => {
        const made = await post<{ key: string }>('keys', { name: name.value, write: !!write.value, project: only.value || null, days: Number(days.value) || null });
        fresh = made.key;
        shown.replaceChildren(note('This is the only time the key is shown. Treat it like a password: do not paste it into a chat, an email or a project.'), code(fresh));
        showCommands();
        return 'Key made. Go on with step 2. Access keys lists all your keys.';
      }, true)),
      shown,
      heading('2. Connect your AI client'),
      commands,
      heading('3. Tell it how to work'),
      note('Paste this to the AI at the start of a conversation. It has no key in it.'),
      code(prompt()),
    );
  }

  /** Projects, and so the AI's way to them, are on the server: without one there is nothing to connect to. */
  function needsServer(): void {
    page.replaceChildren(
      note('AI clients work on the projects kept on the server, and this page is not connected to one.'),
      heading('Start the server'),
      note('In the editor\'s folder, run:'),
      code('npm run server'),
      note('Then open the address it prints. Your projects are saved there, and this tab gives you a command with everything already filled in.'),
    );
  }

  const show = (tab: Tab) => {
    foot.textContent = '';
    foot.classList.remove('error');
    for (const b of nav.children) b.setAttribute('aria-selected', String((b as HTMLElement).dataset.tab === tab));
    page.replaceChildren(note('Loading…'));
    void Promise.resolve(pages[tab]()).catch(failed);
  };
  for (const [id, text] of tabs) {
    const b = el('button', { type: 'button', textContent: text });
    b.dataset.tab = id;
    b.setAttribute('role', 'tab');
    b.addEventListener('click', () => show(id));
    nav.append(b);
  }
  show(tabs.some(([id]) => id === start) ? start : 'general');
}
