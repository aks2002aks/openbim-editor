# The organisation server

`bim-server` serves OpenBIM Editor to one person or to a whole organisation. It signs people in with their work email, keeps their projects, lets them share projects and work on them at the same time, and lets each person's own AI client in. It is one program, written in Rust on the same core as the editor. It keeps everything in one folder and needs no database.

Without it the editor still works on its own: projects then stay in the browser and in the files you save.

## Start it

You need a Rust toolchain and Node.js.

```bash
npm install && npm run build
npm run server
```

It prints a link with a setup code in it. Open that link. Only somebody with the code can set the server up.

While you work on the editor's own code, `npm run dev` uses this server too, so its page shows the same projects.

## Set it up

The first page asks who will use the installation.

**Just me.** Nobody signs in. The server answers on this computer only and refuses everything else. You can change to an organisation later, in Settings, Organisation; your projects come along.

**My organisation.** You give:

| What | Why |
|---|---|
| Name | Shown when signing in and in emails |
| Email domains, such as `easykey.com, ssg.com` | Only people with an email at exactly one of these can sign in. Public ones such as gmail.com are refused |
| Address of this server | Links in emails, and the AI set-up, start with it |
| A no-reply mailbox: address, password, mail server | Sign-in codes are sent from it. Google and Microsoft mailboxes usually need an app password; ask your mail administrator whether sending over SMTP is allowed |
| Your name and work email | You become the first administrator |

A code is sent to you through that mailbox. Typing it finishes the setup, so an organisation is never left with a mailbox that does not work.

## Signing in

People type their work email and then the six-figure code sent to it. There are no passwords. A code works once, for 10 minutes and five tries. A sign-in lasts until 30 days without use. Nobody has to be added first. An administrator can block a person, which signs them out at once, and can take over their projects.

If email stops working, start the server with `sh scripts/server.sh --recover`: it prints a sign-in code for an administrator.

## Projects

With a server, **Save** and **Open** in the top bar are about the server. Once a project is on it, every change is saved as it is made. The File menu still opens and saves files. A project's owner can delete it from the list that Open shows; that is for good.

**Share** gives people in the organisation the right to view or to edit, by email or for anyone who has the link. People always sign in first, so a link is of no use outside the organisation.

## Working together

Until somebody starts collaboration, one person edits at a time and the others look on, seeing each change. **Collaborate, Start collaboration** lets everyone who may edit do so at once. It follows the way worksharing works in Revit, without the step of synchronising:

- Changing an element borrows it. While it is yours nobody else can change it, and a change they try is put back.
- It is free again a minute after your last change to it, once it is no longer selected; after ten minutes in any case; or when you leave.
- To keep something longer, check out the elements selected, or a workset. It is yours until you give it back or leave.
- To get something somebody else holds, select it and press **Ask for it**. They are told, and give it or keep it.
- You see the others' pointers and what they have selected in the plan.
- Undo takes back only what you did.

If the connection drops, you can go on. What you did is sent when it is back, and is put back if somebody else has taken the element meanwhile.

## AI clients

An administrator turns the MCP server on in **Settings, MCP server**. It is then at `/mcp` of the same address, or on a port of its own if one is given.

Each person connects their own Claude, Codex, Gemini or other MCP client in **Settings, Connect AI**, in three steps: make an access key, run one command, and paste one text that tells the AI how to work. The key stands for the person: the AI can open what they can open and no more. A key can be limited to reading, to one project and in time, and can be deleted at any moment in **Settings, Access keys**, which lists every key a person has made, and for an administrator everybody's. Only its fingerprint is kept on the server.

The AI keeps to the same rules as people. It cannot change an element somebody else is working on, and everyone with the project open sees what it draws as it draws it.

What the tools return goes to the AI company whose client is used. The server itself sends projects nowhere.

## Host it

The server listens on its own machine only, on port 5187. For other people to reach it:

1. Put a web server in front that speaks HTTPS, such as Caddy or nginx, and pass everything on to `127.0.0.1:5187`. Keep the `Host` header. Do not buffer answers: live changes are a stream. With Caddy the whole configuration is:

   ```
   bim.easykey.com {
     reverse_proxy 127.0.0.1:5187
   }
   ```

2. Give that `https://` address as the address of the server when you set it up. Sign-ins are then kept to encrypted connections.

| Setting | Meaning | Unless given |
|---|---|---|
| `PORT` | The port it listens on | 5187 |
| `HOST` | The address it listens on | 127.0.0.1 |
| `DATA` | The folder it keeps everything in | `server/data/organisation` |
| `PAGES` | The built editor | `dist` |
| `BIM_SECRET` | A long secret that locks the mailbox password | a key file in `DATA` |
| `TRUST_PROXY=1` | The proxy in front adds `X-Forwarded-For`; used to count sign-in codes asked for by address | off |

**Back up** the `DATA` folder. It holds every project, and the mailbox password encrypted together with its key, unless you set `BIM_SECRET`: treat a copy as confidential.

## Limits

- One server process a folder. It suits a team working from one machine; it does not spread over several.
- A project can be 50 MB.
- Files are written within a second of a change. A power cut in that second can lose it.
- There is no history of earlier versions to go back to. Save a copy as a file at the milestones that matter.
- A linked file (Revit, IFC, DXF, a scan or a picture) shows only to the person who opened it. The exact shapes of an imported IFC file are kept with the project and show to everyone.
