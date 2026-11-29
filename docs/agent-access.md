# Agent access (MCP) — for Martijn only

Decision 38 (Martijn, 29 November 2026). An AI agent (Claude Code, Claude Desktop or any other MCP
client) may read, and if allowed draft and send, the mail of a few chosen own addresses, and
nothing else. Martijn's case: his agent handles the webwinkel support mail (`martijn@webwinkel.test`,
`updates@webwinkel.test`) and never sees `martijn@mardax.tech`.

Windows only. Not on the phone. The family never sees it.

## Where it lives

- **Hidden menu.** Tapping the version number in Help seven times shows "Geavanceerd" under
  Instellingen (like Android's developer options), with the line "Geavanceerd staat aan". The
  same seven taps hide it again. Kept in `kv` (`advanced.unlocked`), per PC. Hiding the menu does not
  switch agent access off; the switch below does.
- **Instellingen > Geavanceerd > Toegang voor een AI-agent.**
  - One switch, "Agent-toegang", off by default.
  - A list of own addresses. Only addresses the app already knows can be added: a mailbox's own
    address or one of its "Andere adressen in dit postvak" (decision 32). No free text, so no
    typing mistake can open the wrong mail.
  - Per address three choices: **Lezen** (always on when the address is listed), **Concepten
    maken**, **Versturen**.
  - "Instellingen voor Claude kopiëren": copies the `mcpServers` block with the helper's real path,
    to paste into Claude Desktop's or Claude Code's configuration.
  - "Laatste acties van de agent": the last 50 calls (time, tool, message subject), from the log.

## How the agent connects

A small helper, `vem-mcp.exe`, installed next to the app. The agent's client starts it and talks MCP
over stdio (the official Rust SDK, `rmcp`; check its current docs before building). There is no port
to open and nothing listens on the network. The helper:

- opens the app's own store (the same `index.sqlite` and `.eml` files; WAL with a busy wait, as the
  Android service already does), so it works when the app is closed;
- has **no network at all and no secrets**: it never opens the secrets file, never talks IMAP or
  SMTP;
- reads its scope from the store at every call, so a change in Instellingen counts at once;
- refuses to start (a clear MCP error, `VEM-AGENT-…`) when "Agent-toegang" is off.

## The filter

Enforced in `vem-core` (a new `agent` module), not in the helper, and not in what the agent asks:
every query goes through one function that adds the scope, and tests prove that nothing outside it
comes back.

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
| `search_mail` | Lezen | The app's own search (three levels become an `address` and `folder` filter), newest first, at most 50 per page |
| `read_message` | Lezen | Headers, plain text (HTML turned to text by the existing cleaner), attachment names and sizes |
| `read_thread` | Lezen | The messages of one thread that are in scope |
| `get_attachment` | Lezen | One attachment's bytes, at most 10 MB |
| `create_draft` | Concepten maken | A new message or a reply, from a listed address, saved in that mailbox's Concepten through the same path as the Write screen |
| `send_draft` | Versturen | Puts one of its own drafts in Postvak UIT |

Not offered: move, delete, flag, mark read, tags, changing settings, contacts. The agent cannot
change mail on the server except by sending.

## Sending

- `send_draft` only sends a draft the agent made itself, and only from a listed address that has
  **Versturen**. The draft's From and the SMTP envelope sender are that address.
- It goes into Postvak UIT like any message: the running app sends it, with the usual ten seconds of
  "Ongedaan maken" (C3), and a copy lands in Verzonden items. While the app is closed it waits in
  Postvak UIT. So the helper still needs no password.
- A Windows notification says "De agent verstuurt een bericht aan …" with "Ongedaan maken", so a
  send is never silent.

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
- **Logged.** Every call is written to the app log as tool name, message key and result, never the
  mail text.

## Not in this version

Local folders, the phone, an HTTP transport, rules ("only reply to people in the thread"), more
tools. Each is a new decision.
