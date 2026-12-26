/** Everything about people: setting the server up, signing in, the projects on it, sharing them and working together. */

import { dialog, el, field, select } from './dialogs';
import type { Project, Store } from './model';
import { ago, colourOf, get, post, refreshStatus, remove, server, type ProjectDetails, type ProjectRow, type Role } from './server';
import type { Together } from './together';

type Say = (message: string, isError?: boolean) => void;

/** A button that runs something and shows in `foot` that it is working, and what came of it. */
export function action(foot: HTMLElement, text: string, run: () => Promise<string | void>, main = false): HTMLButtonElement {
  const button = el('button', { type: 'button', textContent: text, class: main ? 'primary' : '' });
  button.addEventListener('click', async () => {
    button.disabled = true;
    foot.classList.remove('error');
    foot.textContent = 'Working…';
    try {
      foot.textContent = (await run()) ?? '';
    } catch (err) {
      foot.classList.add('error');
      foot.textContent = (err as Error).message;
    }
    button.disabled = false;
  });
  return button;
}

/** A dialog that has to be dealt with before anything else: it has no Close, and Escape leaves it open. */
function gate(title: string): { box: HTMLDialogElement; body: HTMLElement; foot: HTMLElement } {
  const parts = dialog(title, false);
  parts.box.classList.add('gate');
  parts.body.classList.add('stack');
  parts.box.addEventListener('cancel', (e) => e.preventDefault());
  parts.box.querySelector('.dialog-bar > button')?.remove();
  return parts;
}
const note = (textContent: string): HTMLElement => el('p', { class: 'note', textContent });
/** Pressing Enter in a field presses the dialog's main button. */
const onEnter = (box: HTMLElement): void => {
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.target as HTMLElement).tagName === 'INPUT') {
      e.preventDefault();
      box.querySelector<HTMLButtonElement>('button.primary:not(:disabled)')?.click();
    }
  });
};

/** The fields of the no-reply mailbox, filled in from what is known of it. */
export function mailboxFields(was?: { host: string; port: number; security: string; address: string; username: string }): { node: HTMLElement; read: () => Record<string, unknown> } {
  const address = el('input', { type: 'email', value: was?.address ?? '', placeholder: 'no-reply@easykey.com', autocomplete: 'off' });
  const password = el('input', { type: 'password', placeholder: was ? 'unchanged' : '', autocomplete: 'new-password' });
  const host = el('input', { value: was?.host ?? '', placeholder: 'smtp.easykey.com' });
  const port = el('input', { type: 'number', value: String(was?.port ?? 587), min: '1', max: '65535' });
  const security = select([['starttls', 'STARTTLS (port 587)'], ['tls', 'TLS (port 465)'], ['none', 'None (only a mail server on this machine)']], was?.security ?? 'starttls', (v) => {
    if (v !== 'none') port.value = v === 'tls' ? '465' : '587';
  });
  const username = el('input', { value: was?.username ?? '', placeholder: 'only if it is not the address', autocomplete: 'off' });
  const provider = select([['', 'Other'], ['smtp.gmail.com', 'Google Workspace'], ['smtp.office365.com', 'Microsoft 365'], ['smtp.zoho.com', 'Zoho Mail']], ['smtp.gmail.com', 'smtp.office365.com', 'smtp.zoho.com'].includes(was?.host ?? '') ? was!.host : '', (v) => {
    if (!v) return;
    host.value = v;
    port.value = '587';
    security.value = 'starttls';
  });
  return {
    node: el('div', {}, field('No-reply address', address), field('Its password', password), field('Mail service', provider), field('Mail server', host), field('Encryption', security), field('Port', port), field('User name', username)),
    read: () => ({ address: address.value, password: password.value, host: host.value, port: Number(port.value), security: security.value, username: username.value.trim() }),
  };
}

/** The code's field, with room for six figures. */
const codeField = (): HTMLInputElement => el('input', { inputMode: 'numeric', autocomplete: 'one-time-code', maxLength: 9, placeholder: '6 figures', class: 'code' });

/**
 * The first time: is this for one person or an organisation? Resolves when the server is set up. With
 * `organisationOnly`, an individual's server is made into an organisation's, and it can be put off.
 */
export function openSetup(organisationOnly = false): Promise<void> {
  const { box, body, foot } = organisationOnly ? { ...dialog('Set up an organisation', false) } : gate('Set up OpenBIM Editor');
  body.classList.add('stack');
  onEnter(box);
  const setupCode = new URLSearchParams(location.search).get('setup') ?? '';
  return new Promise((resolve) => {
    const finish = async () => {
      await refreshStatus();
      history.replaceState(null, '', location.pathname);
      box.close();
      resolve();
    };
    const choose = () => {
      const card = (title: string, text: string, go: () => void) => {
        const b = el('button', { type: 'button', class: 'choice' }, el('strong', { textContent: title }), el('span', { textContent: text }));
        b.addEventListener('click', go);
        return b;
      };
      foot.textContent = '';
      body.replaceChildren(
        note('Who will use this installation?'),
        card('Just me', 'Individual use on this computer. No sign-in and no email to set up. You can change to an organisation later.', async () => {
          try {
            foot.textContent = 'Working…';
            await post('setup/individual', { setupCode });
            await finish();
          } catch (err) {
            foot.textContent = (err as Error).message;
          }
        }),
        card('My organisation', 'People sign in with a code sent to their work email, share projects and work on them together.', organisation),
      );
    };
    const organisation = () => {
      foot.textContent = '';
      const name = el('input', { placeholder: 'EasyKey' });
      const domains = el('input', { placeholder: 'easykey.com, ssg.com' });
      const url = el('input', { value: location.origin });
      const adminName = el('input', { placeholder: 'Your name' });
      const adminEmail = el('input', { type: 'email', placeholder: 'you@easykey.com' });
      const mailbox = mailboxFields();
      const next = action(foot, 'Send me a code', async () => {
        await post('setup/organisation', { setupCode, name: name.value, domains: domains.value.split(/[\s,;]+/), url: url.value, adminName: adminName.value, adminEmail: adminEmail.value, mailbox: mailbox.read() });
        confirm(adminEmail.value.trim());
        return '';
      }, true);
      const back = el('button', { type: 'button', textContent: 'Back' });
      back.addEventListener('click', choose);
      body.replaceChildren(
        el('h4', { textContent: 'Organisation' }),
        field('Name', name),
        field('Email domains', domains),
        note('Only people with an email at one of these domains can sign in. Separate several with commas.'),
        field('Address of this server', url),
        ...(url.value.startsWith('http://') ? [note('People on other computers need an address that starts with https://, or their sign-in could be read on the way.')] : []),
        el('h4', { textContent: 'No-reply mailbox' }),
        note('Sign-in codes are sent from here. Google and Microsoft mailboxes usually need an app password. The password is kept encrypted on the server.'),
        mailbox.node,
        el('h4', { textContent: 'First administrator' }),
        field('Your name', adminName),
        field('Your work email', adminEmail),
        el('div', { class: 'row end' }, ...(organisationOnly ? [] : [back]), next),
      );
      name.focus();
    };
    const confirm = (email: string) => {
      const code = codeField();
      const back = el('button', { type: 'button', textContent: 'Back' });
      back.addEventListener('click', organisation);
      body.replaceChildren(
        note(`We sent a code to ${email} from your no-reply mailbox. Type it to finish. If it does not arrive, look in the spam folder or go back and check the mailbox.`),
        field('Code', code),
        el('div', { class: 'row end' }, back, action(foot, 'Finish setup', async () => {
          await post('setup/confirm', { setupCode, code: code.value });
          await finish();
        }, true)),
      );
      code.focus();
    };
    if (organisationOnly) return organisation();
    if (setupCode) return choose();
    const typed = el('input', { autocomplete: 'off' });
    body.append(
      note('This server has not been set up. Open the setup link shown where it was started, or type the setup code at the end of that link.'),
      field('Setup code', typed),
      el('div', { class: 'row end' }, action(foot, 'Continue', async () => {
        await post('setup/check', { setupCode: typed.value.trim() });
        location.search = `?setup=${encodeURIComponent(typed.value.trim())}`;
      }, true)),
    );
  });
}

/** Sign in with a code sent by email. Resolves once somebody is signed in and has a name. */
export function openSignIn(message = ''): Promise<void> {
  const { box, body, foot } = gate(`Sign in${server()?.organisation ? ` to ${server()?.organisation}` : ''}`);
  onEnter(box);
  return new Promise((resolve) => {
    const email = el('input', { type: 'email', autocomplete: 'email', placeholder: 'you@your-organisation.com' });
    const ask = () => {
      foot.textContent = '';
      const have = el('button', { type: 'button', textContent: 'I have a code' });
      have.addEventListener('click', () => check());
      body.replaceChildren(
        note(message || 'Type your work email address. We will send you a code to sign in with; there is no password.'),
        field('Work email', email),
        el('div', { class: 'row end' }, have, action(foot, 'Send code', async () => {
          await post('login', { email: email.value });
          check();
          return '';
        }, true)),
      );
      email.focus();
    };
    const check = () => {
      foot.textContent = '';
      const code = codeField();
      const back = el('button', { type: 'button', textContent: 'Back' });
      back.addEventListener('click', ask);
      body.replaceChildren(
        note(`Type the code sent to ${email.value.trim() || 'your email'}. It works for 10 minutes. If it does not arrive, look in the spam folder.`),
        field('Code', code),
        el('div', { class: 'row end' }, back, action(foot, 'Sign in', async () => {
          await post('verify', { email: email.value, code: code.value });
          await refreshStatus();
          if (server()?.me?.name) return done();
          name();
        }, true)),
      );
      code.focus();
    };
    const name = () => {
      foot.textContent = '';
      const input = el('input', { autocomplete: 'name' });
      body.replaceChildren(
        note('What should others see when you work together?'),
        field('Your name', input),
        el('div', { class: 'row end' }, action(foot, 'Continue', async () => {
          await post('me', { name: input.value });
          await refreshStatus();
          done();
        }, true)),
      );
      input.focus();
    };
    const done = () => {
      box.close();
      resolve();
    };
    if (server()?.me) name();
    else ask();
  });
}

const ROLE: Record<Role, string> = { owner: 'yours', edit: 'can edit', view: 'can view' };

/** Put a project on the server and open it there. Returns its name. */
export async function addProject(project: Project, together: Together, shapes: object | null = null): Promise<string> {
  const { id, name } = await post<{ id: string; name: string }>('projects', { project });
  if (shapes) await post(`projects/${id}/shapes`, shapes);
  await together.open(id);
  return name;
}

/** The projects on the server: open one, make one, put the one on screen there. */
export function openProjects(store: Store, together: Together, say: Say, empty: () => Project, toServer: (project: Project) => Promise<string>): void {
  const { box, body, foot } = dialog('Projects on the server', true);
  body.classList.add('stack');
  const list = el('div', {});
  const add = async (project: Project, put: (project: Project) => Promise<string>) => {
    await put(project);
    box.close();
    say(`"${project.name}" is on the server. Changes are saved as you make them.`);
  };
  const name = el('input', { placeholder: 'Name of a new project' });
  body.append(
    el('div', { class: 'row' }, name, action(foot, 'New project', async () => {
      if (!name.value.trim()) throw new Error('Type a name for the new project.');
      await add({ ...empty(), name: name.value.trim() }, (project) => addProject(project, together));
    }, true)),
    ...(together.project ? [] : [el('div', { class: 'row' }, action(foot, `Add "${store.project.name}" to the server`, () => add(structuredClone(store.project), toServer)), el('span', { class: 'note inline', textContent: 'The project on screen is only in this browser.' }))]),
    list,
  );
  const show = async () => {
    const rows = await get<ProjectRow[]>('projects');
    if (!rows.length) return list.replaceChildren(note('There are no projects yet.'));
    const table = el('table', {});
    table.createTHead().append(el('tr', {}, ...['Project', 'Owner', 'Changed', 'You', ''].map((textContent) => el('th', { textContent }))));
    const tbody = table.createTBody();
    for (const p of rows) {
      const open = action(foot, together.project?.id === p.id ? 'Open now' : 'Open', async () => {
        if (together.project?.id !== p.id) await together.open(p.id);
        box.close();
      });
      const buttons = el('div', { class: 'row' }, open);
      if (p.role === 'owner') {
        if (server()?.mode === 'organisation') buttons.append(action(foot, 'Share', async () => openShare(p.id, say)));
        buttons.append(
          action(foot, 'Delete', async () => {
            if (!window.confirm(`Delete "${p.name}" from the server for everyone? This cannot be undone.`)) return;
            if (together.project?.id === p.id) together.leave();
            await remove(`projects/${p.id}`);
            await show();
            return `"${p.name}" was deleted.`;
          }),
        );
      }
      tbody.append(el('tr', {}, el('td', { textContent: p.name }), el('td', { textContent: p.ownerName }), el('td', { textContent: ago(p.changed) }), el('td', { textContent: p.live ? `${ROLE[p.role]}, collaboration on` : ROLE[p.role] }), el('td', {}, buttons)));
    }
    list.replaceChildren(el('div', { class: 'table' }, table));
  };
  void show().catch((err) => (foot.textContent = (err as Error).message));
}

/** Copy a text, and say so on the button. */
export function copyButton(text: () => string, label = 'Copy'): HTMLButtonElement {
  const b = el('button', { type: 'button', textContent: label });
  b.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(text());
      b.textContent = 'Copied';
    } catch {
      b.textContent = 'Select the text and copy it';
    }
    window.setTimeout(() => (b.textContent = label), 2000);
  });
  return b;
}

/** Who a project is shared with, and what its link lets people do. */
export async function openShare(id: string, say: Say): Promise<void> {
  let details = await get<ProjectDetails>(`projects/${id}`);
  const people = await get<{ email: string; name: string }[]>('people').catch(() => []);
  const { body, foot } = dialog(`Share "${details.name}"`, false);
  body.classList.add('stack');
  const send = async (change: object): Promise<void> => {
    details = await post<ProjectDetails>(`projects/${id}/share`, change);
    draw();
  };
  const draw = () => {
    const url = el('input', { value: details.url, readOnly: true });
    if (details.role !== 'owner') {
      body.replaceChildren(note(`${details.ownerName} owns this project and decides who can open it.`), el('div', { class: 'row' }, url, copyButton(() => details.url, 'Copy link')));
      return;
    }
    const email = el('input', { type: 'email', placeholder: 'colleague@your-organisation.com' });
    const known = el('datalist', { id: 'share-people' }, ...people.filter((p) => p.email !== details.owner).map((p) => new Option(p.name, p.email)));
    email.setAttribute('list', 'share-people');
    const role = select([['edit', 'can edit'], ['view', 'can view']], 'edit', () => undefined);
    const tell = el('input', { type: 'checkbox', checked: true });
    const attempt = (change: object) => void send(change).catch((err) => (foot.textContent = (err as Error).message));
    body.replaceChildren(
      el('div', { class: 'row' }, email, known, role, action(foot, 'Share', async () => {
        const to = email.value.trim();
        await send({ people: { [to]: role.value }, notify: tell.checked });
        const missed = details.notTold?.length;
        say(`Shared with ${to}.`);
        return missed ? `Shared with ${to}, but the email to them could not be sent. Send them the link yourself.` : `Shared with ${to}.`;
      }, true)),
      el('label', { class: 'check' }, tell, 'Send them an email with the link'),
      el('h4', { textContent: 'People with access' }),
      el('div', { class: 'people' },
        el('div', { class: 'row' }, el('span', { class: 'grow', textContent: `${details.ownerName} (you)` }), el('span', { class: 'note inline', textContent: 'owner' })),
        ...details.people.map((p) =>
          el('div', { class: 'row' }, el('span', { class: 'grow', textContent: p.name === p.email.split('@')[0] ? p.email : `${p.name} · ${p.email}` }), select([['edit', 'can edit'], ['view', 'can view'], ['', 'remove']], p.role, (v) => attempt({ people: { [p.email]: v || null } }))),
        ),
      ),
      el('h4', { textContent: 'Link' }),
      field('Anyone in the organisation', select([['', 'cannot open it by the link'], ['view', 'can view with the link'], ['edit', 'can edit with the link']], details.link ?? '', (v) => attempt({ link: v || null }))),
      el('div', { class: 'row' }, url, copyButton(() => details.url, 'Copy link')),
      note('People always sign in with their work email first. Nobody outside the organisation can open the link.'),
    );
  };
  draw();
}

/** A round mark with a person's first letters. */
export const badge = (name: string, email: string): HTMLElement => {
  const letters = name.trim().split(/\s+/).map((w) => w[0]).slice(0, 2).join('').toUpperCase() || '?';
  const b = el('span', { class: 'badge', textContent: letters, title: name });
  b.style.background = colourOf(email);
  return b;
};

/** Working together: who is here, who works on what, asking for it and letting it go. */
export function openCollaborate(store: Store, together: Together): void {
  const { box, body, foot } = dialog('Collaborate', false);
  body.classList.add('stack');
  const run = (text: string, go: () => Promise<unknown>, main = false) => action(foot, text, async () => void (await go()), main);
  const draw = () => {
    if (!box.isConnected) return;
    if (!together.project) return body.replaceChildren(note('Open a project from the server first.'));
    const me = together.me;
    const editor = together.role !== 'view';
    const pen = together.people.find((p) => p.conn === together.pen);
    const nodes: Node[] = [];
    nodes.push(
      note(together.live
        ? 'Collaboration is on. Everyone who can edit works on the project at the same time. An element is yours while you change it, and free again a minute after.'
        : `Collaboration is off. One person edits at a time${pen ? `: now ${pen.conn === together.conn ? 'you' : pen.name}` : ''}, and the others see the changes as they are made.`),
    );
    if (editor) nodes.push(el('div', { class: 'row' }, run(together.live ? 'Stop collaboration' : 'Start collaboration', () => together.setLive(!together.live), !together.live)));
    for (const r of together.requests) {
      nodes.push(el('div', { class: 'row request' }, el('span', { class: 'grow', textContent: `${r.name} asks for ${together.label(r.id)}` }), run('Give it', () => together.answer(r, true), true), run('Keep it', () => together.answer(r, false))));
    }
    nodes.push(el('h4', { textContent: 'Here now' }));
    for (const p of together.people) {
      const what = p.role === 'view' ? 'viewing' : together.live || p.conn === together.pen ? 'editing' : 'looking on';
      const row = el('div', { class: 'row' }, badge(p.name, p.email), el('span', { class: 'grow', textContent: `${p.name}${p.conn === together.conn ? ' (you)' : p.email === me ? ' (you, another window)' : ''}` }), el('span', { class: 'note inline', textContent: what }));
      if (!together.live && p.role !== 'view' && p.conn !== together.pen && (together.pen === together.conn || together.role === 'owner')) row.append(run(p.conn === together.conn ? 'Edit myself' : 'Let them edit', () => together.givePen(p.conn)));
      nodes.push(row);
    }
    if (together.live) {
      const held = Object.entries(together.holds);
      const others = held.filter(([k, h]) => h.email !== me && k.startsWith('element:'));
      const mine = held.filter(([, h]) => h.email === me).map(([k]) => k);
      nodes.push(el('h4', { textContent: 'Being worked on' }));
      if (!held.length) nodes.push(note('Everything is free.'));
      for (const [k, h] of others.slice(0, 30)) {
        const id = k.slice(8);
        const row = el('div', { class: 'row' }, el('span', { class: 'grow', textContent: `${together.label(id)}: ${together.nameOf(h.email)}` }));
        if (editor) row.append(run('Ask for it', () => together.askFor(id)));
        nodes.push(row);
      }
      if (others.length > 30) nodes.push(note(`and ${others.length - 30} more.`));
      if (editor) {
        nodes.push(
          el('div', { class: 'row' },
            run('Check out selection', () => {
              const ids = store.selectedIds();
              return ids.length ? together.checkOut(ids.map((id) => `element:${id}`)) : Promise.reject(new Error('Select the elements to check out first.'));
            }),
            ...(mine.length ? [run(`Give back all of mine (${mine.length})`, () => together.checkOut([], mine))] : []),
          ),
          note('Check something out to keep it yours until you give it back or leave.'),
        );
      }
      const sets = store.project.worksets ?? [];
      if (sets.length && editor) {
        nodes.push(el('h4', { textContent: 'Worksets' }));
        for (const w of sets) {
          const h = together.holds[`workset:${w.id}`];
          const row = el('div', { class: 'row' }, el('span', { class: 'grow', textContent: `${w.name}: ${!h ? 'free' : h.email === me ? 'yours' : together.nameOf(h.email)}` }));
          if (!h || h.email === me) row.append(run(h ? 'Give back' : 'Check out', () => together.checkOut(h ? [] : [`workset:${w.id}`], h ? [`workset:${w.id}`] : [])));
          nodes.push(row);
        }
      }
    }
    body.replaceChildren(...nodes);
  };
  together.subscribe(draw);
  draw();
}
