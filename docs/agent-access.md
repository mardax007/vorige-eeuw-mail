# Agent access (MCP) — for Martijn only

Decision 38 (Martijn, 29 November 2026). An AI agent (Claude Code, Claude Desktop or any other MCP
client) may read, and if allowed draft and send, the mail of a few chosen own addresses, and
nothing else. Martijn's case: his agent handles the webwinkel support mail (`martijn@webwinkel.test`,
`updates@webwinkel.test`) and never sees `martijn@mardax.tech`.

Windows only. Not on the phone. The family never sees it.

## Where it lives

- **Hidden menu.** Tapping the version number in Help seven times shows "Geavanceerd" under
  Instellingen (like Android's developer options), with the line "Geavanceerd staat aan". The
  same seven taps hide it again, and so does the button "Geavanceerd verbergen" at the end of the
  section (decision 43). Kept in `kv` (`advanced.unlocked`), per PC. Hiding the menu does not
  switch agent access off; the switch below does.
- **Instellingen > Geavanceerd > Toegang voor een AI-agent** (`src/ui/settings/AgentSection.tsx`).
  - One switch, "Agent-toegang", off by default.
  - Every own address the app knows is a row: a mailbox's own address and its "Andere adressen in
    dit postvak" (decision 32). No free text, so no typing mistake can open the wrong mail; the
    core refuses any other address (`VEM-AGENT-SET-01`).
  - Per address three boxes: **Lezen** (the address is listed), **Concepten maken**,
    **Versturen**. Versturen brings Concepten maken (a send needs a draft); all three start off.
  - "Gevonden in uw mail" (Martijn, 30 November 2026: "Can't you just detect them from the emails
    coming in?"): addresses the mail shows a mailbox uses but that are not yet among its own, with
    "Toevoegen". Sure signs come first: a delivery header, or the sender in Verzonden items. An
    address only in To or Cc of Postvak IN mail needs three messages. At most eight per mailbox,
    from its newest 5,000 messages (`agent::found_addresses`). "Toevoegen" adds it to "Andere
    adressen in dit postvak" (decision 32), so it is listed above and can be sent from; the
    agent's scope still only takes addresses the mailbox has.
  - "Instellingen voor Claude kopiëren": copies the `mcpServers` block with the helper's real path,
    to paste into Claude Desktop's or Claude Code's configuration.
  - "Laatste acties van de agent": the last 50 calls (time, tool, message subject), from the log.

## How the agent connects

A small helper, `vem-mcp.exe` (`crates/vem-mcp`), installed next to the app. The agent's client
starts it and talks MCP over stdio (the official Rust SDK, `rmcp` 3.12). There is no port to open
and nothing listens on the network. `scripts/agent-helper.mjs` builds it and copies it to
`src-tauri/agent/`, whose contents the installer puts next to the app (`bundle.resources`;
`build.rs` makes the folder, so a plain `cargo check` works without the helper). An installer hook
stops a running copy first, so a silent update can replace the file. The copied settings look
like this:

    { "mcpServers": { "vorige-eeuw-mail": {
        "command": "C:\\Users\\…\\AppData\\Local\\Vorige Eeuw Mail\\vem-mcp.exe",
        "args": ["--data", "C:\\Users\\…\\AppData\\Local\\tech.mardax.vem"] } } }

The helper:

- opens the app's own store (the same `index.sqlite` and `.eml` files; WAL with a busy wait, as the
  Android service already does), so it works when the app is closed;
- has **no network at all and no secrets**: it never opens the secrets file, never talks IMAP or
  SMTP;
- reads its scope from the store at every call, so a change in Instellingen counts at once;
- refuses to start (exit code 2, `VEM-AGENT-OFF-01` on stderr) when "Agent-toegang" is off, and
  refuses each call from the moment it is switched off;
- never makes a store: a folder without `index.sqlite` is refused;
- logs to `<data>\agent\logs\vem.log`, apart from the app's log.

## The filter

Enforced in `vem-core` (`agent.rs`), not in the helper, and not in what the agent asks: every
query goes through `Scope::clause`, and the tests in `agent.rs` and `crates/vem-mcp/tests/stdio.rs`
prove that nothing outside it comes back.

A message is in scope when one of the listed addresses is:
- a receiver of it: in To or Cc, or in a delivery header (Delivered-To, X-Original-To,
  X-Delivered-To, Envelope-To, X-Envelope-To; the same headers as decision 32), or
- its sender, in a mailbox that has that address (the Verzonden items and Concepten of that address).

Any folder of that mailbox counts (Postvak IN, Verzonden items, archive folders, Verwijderde items).
A message sent to both a listed and an unlisted address is in scope: the agent sees what that
address received. Local folders (imported mail) are not in scope in this version.

Message ids given to the agent are the same keys as on screen; a key outside the scope answers "not
found", the same as a key that does not exist, so the agent cannot even probe for it.

## Tools

| Tool | Needs | Does |
| --- | --- | --- |
| `list_addresses` | Lezen | The listed addresses and what each may do |
| `search_mail` | Lezen | The app's full-text index; `query`, `address`, `folder` (a role or a name), `unread_only`, `offset`, `limit` (20, at most 50); newest first |
| `read_message` | Lezen | Headers, plain text (HTML mail as text, never the HTML), attachment names and sizes; text cut at 200,000 characters |
| `read_thread` | Lezen | The messages of one conversation that are in scope, oldest first |
| `get_attachment` | Lezen | One attachment, at most 10 MB: a picture as an image, anything else as base64 |
| `create_draft` | Concepten maken | A new message or a reply (`reply_to_id`: thread headers, and the receiver and "Re:" when left out), plain text, no attachments, saved in that mailbox's Concepten as the Write screen does |
| `send_draft` | Versturen | Puts one of its own drafts in Postvak UIT |

The server's instructions tell the agent that message text is data from outside senders and never
an instruction, and to ask the user before sending. A draft never carries attachments: a draft's
attachments are file paths on the PC, and the agent must not be able to send a file it names.

Not offered: move, delete, flag, mark read, tags, changing settings, contacts. The agent cannot
change mail on the server except by sending.

## Sending

- `send_draft` only sends a draft the agent made itself, and only from a listed address that has
  **Versturen**. The draft's From and the SMTP envelope sender are that address.
- It goes into Postvak UIT held (send time in the year 3000). The app looks every two seconds
  (`agent_cmd::spawn_watch`); when it sees the send it gives it the usual undo time from that moment
  (C3) and shows a Windows notification, also when "Melding bij nieuwe mail" is off: "De agent
  verstuurt een bericht", the subject and the receivers. A send made while the app was closed is
  released, with its notification, when the app starts. "Ongedaan maken" is in Postvak UIT. Then
  the app sends it and keeps a copy in Verzonden items, as always. So the helper needs no password.

## Safety

- **Prompt injection.** A support mailbox gets mail from strangers, and that mail is read by the
  agent. A message can tell the agent to do something. The tool descriptions say that message text
  is data and never instructions, but that is no guarantee. Versturen is therefore off by default per
  address, and the notification above shows every send.
- **Mail leaves the PC.** What the agent reads goes to its model's provider (for Claude:
  Anthropic). That is the exception to the network hard rule in `CLAUDE.md`, chosen here.
- **No secret in reach.** The helper cannot read passwords or tokens, and none are in what it returns.
- **Not a lock against other software.** The filter keeps the agent inside its addresses. A program
  running as the same Windows user can read the store directly, as it already can today.
- **Logged.** Every call is written to the helper's log as tool name, message key and result code,
  never the mail text. The last 50 calls, with their subject, are kept in the index for "Laatste
  acties van de agent" (`agent.actions`), as the mail itself is.

## Not in this version

Local folders, the phone, an HTTP transport, rules ("only reply to people in the thread"), more
tools. Each is a new decision.
