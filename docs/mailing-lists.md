# Newsletters and mailing lists (decision 39)

Martijn, 30 November 2026: "automatically detect mailing lists, add option to separate it into its
own folder/group and unsubscribing/hiding/deleting all mails". His four choices are in
`DECISIONS.md`, decision 39. This file is how it is built.

## Recognising list mail

A message is list mail when its header says so (`parse.rs`, `list_headers`):

- `List-Id` (RFC 2919): the list is the part between the brackets, lower case. Its name is the
  phrase before the bracket (`"Bol.com nieuws" <nieuws.bol.com>`), encoded words decoded.
- Else `List-Unsubscribe` (RFC 2369) or `Precedence: bulk` / `list`: the list is the sender's
  address. Order confirmations from a shop that sends newsletters land in the same list; that is
  fine, they come from the same place.
- Nothing else. No guessing from the text, the sender's name or the number of receivers.

The list is one row per mailbox and key (`lists` table); each message points to it
(`messages.list_id`). Its name and its ways to unsubscribe come from the newest message that has
them. A message is looked at when it is stored or when its text arrives (`insert_message`,
`set_body`). An index from before decision 39 is looked at in the background, 500 messages at a
time, from the header of each message file (`check_lists_batch`, the housekeeping loop); messages
whose text is still on the server are looked at when it arrives.

The shown name is the list's own name, else the sender's name, else the address.

## Where list mail shows

Per list, one of three (`ListPlace`):

| Choice on screen | `place` | What happens |
| --- | --- | --- |
| In Postvak IN, zoals andere mail | `inbox` | Nothing; the start for every list |
| Apart, onder Nieuwsbrieven | `app` | Left out of Postvak IN, "Alle postvakken", a domain's Postvak IN and their counts, in this app only. The server and other mail programs keep it in Postvak IN |
| Apart, ook op de server | `server` | Moved on the server into the folder `Nieuwsbrieven` (made by a queued step when the mailbox has none; one of that name is used as it is). Mail of the list that comes in later is moved there after each sync |

"Nieuwsbrieven" in the folder pane sits under each mailbox's Postvak IN, as soon as the mailbox has
any list mail. Its number is the unread mail of the lists set apart (not muted). It opens a list of
the mailbox's newsletters, newest first, with how many messages each has and the choices that are
on. Picking one shows its mail (every folder but Verwijderde items, Ongewenste e-mail and the
user's own outgoing folders) with its choices above it. The server folder `Nieuwsbrieven` is shown
as this place, not once more under "Meer mappen". An open message of a list has one line above it:
"Nieuwsbrief: …", with "Afmelden" and "Alle berichten en keuzes".

Moves go through `actions::move_messages`, so they wait for the undo window and reach the server
the same way as the user's own. Back to Postvak IN (or the app only) moves the server folder's mail
of that list back. Mail kept on this computer (imported) has no server: only the first two choices.

## Stil (mute, "Verbergen")

A muted list's mail is out of Postvak IN, never counts as unread (folder counts, the taskbar
number, "Nieuwsbrieven"), and gives no notification. It still shows, normally, under Nieuwsbrieven.
The server's read state is not changed.

## Alles verwijderen

One question with the count ("Alle 12 berichten van X naar Verwijderde items zetten?") and a box
"Ook nieuwe mail van deze nieuwsbrief voortaan meteen verwijderen". Then every message of the list
goes to Verwijderde items with "Ongedaan maken", as any delete (decision 10). Undo also turns the
box's choice off again.

With the box ticked, mail of the list stored after that moment (`delete_after_id`) goes to
Verwijderde items after each sync, and gives no notification. The list stays in the overview while
this is on, with one line and a "Daarmee stoppen" button.

## Afmelden

The best way the list offers (`UnsubscribeWay`), always said first in a question:

1. **One click** (RFC 8058), only when all of this holds: `List-Unsubscribe-Post:
   List-Unsubscribe=One-Click`; an https address in `List-Unsubscribe`; the topmost
   `Authentication-Results` says a DKIM signature of the sender's own domain passed; that signature
   signs both `List-Unsubscribe` and `List-Unsubscribe-Post`; and the server that wrote that verdict
   belongs to the mailbox's own provider (`docs/screens.md`, Safety: the same organisation as its
   IMAP server, or Google for Gmail). The app then sends one POST with
   `List-Unsubscribe=One-Click` to that address: https only, the system's certificates, no cookies,
   no redirect followed, 15 seconds. A 2xx answer is done; anything else is `VEM-LIST-UNSUB-01`
   with the status line as the reply; no answer is `VEM-LIST-UNSUB-02`. The address is never
   logged: it often holds a token that names the subscriber.
2. **By mail**: a message to the `mailto:` address, with its subject and text (or "unsubscribe"),
   from the address the list was sent to when that is one of the mailbox's own (decision 32). It
   goes through Postvak UIT, with undo send.
3. **The web page**: opened in the browser after the question; the address comes from the list's
   own header, never from the screen. Not marked as done, since the app cannot know.

A list that offers none says so, and points to Stil and Alles verwijderen. After 1 and 2 the list
shows "U hebt zich op … afgemeld"; more mail may come for a few days.

Only way 1 contacts anything other than the user's own mail provider: the sender's website. That is
in `CLAUDE.md`, Network.

## Notes

- The choices live in this device's index. A paired phone has its own; the server folder
  `Nieuwsbrieven` shows there as an ordinary folder.
- Two choices act on mail by themselves (the server folder, and deleting new mail). They are the
  only "rules" in the app, one per list, set and undone on the list itself; general rules and
  filters stay out (`features.md`).
- The agent of decision 38 sees list mail as any mail of its addresses.
- Search finds list mail everywhere, also when it is set apart.
