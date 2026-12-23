# Decisions

Decisions belong to Martijn. Claude Code records them here with the date and never fills in an open
one by itself.

## Decided (16 November 2026)

- The app is free and for the family only. It stays simple, setup included.
- A desktop app, not a web app. The first idea (a web app on Firebase with Cloudflare) is dropped.
- Windows on the desktop, then Android. No macOS, Linux or iPhone (Martijn's own iPhone came later:
  decision 42).
- A client for existing mailboxes over IMAP and SMTP. Not a mail host.
- Unsigned installers and APKs are fine. No stores, no paid signing, no reviews.
- Import sources: Outlook (PST) and Windows Live Mail from this computer, and any mailbox over IMAP.
- Thunderbird, Eudora and Apple Mail are excluded as import sources.
- Imported mail can go into the new account's mailbox or stay in local folders next to it.
- First case to serve: import old mail and connect a new Solcon account alongside it.
- The error rule in `errors.md`.
- **Search is fast at three levels:** all mail, one mailbox, one folder. Local index only; first
  results within 0.2 s on 100,000 messages (Martijn asked for fast search; he accepted the 0.2 s
  target).
- **Tags and contacts are in version 1** (Martijn). Tags on the server as IMAP keywords or Gmail
  labels where possible; a simple address book on the device. Details in `features.md`. This answers
  the former question 16.
- **All proposals of the research session are accepted** (Martijn: "I like everything you
  proposed"): the **(review)** and **(research)** lines in `PLAN.md`, all of `sync.md` and
  `screens.md`, and the design details in `features.md`. A later rejection is recorded here.
- **Decision 2, screens framework:** React + TypeScript + Vite.
- **Decision 5, language:** the app is in Dutch. All text still goes through one message catalogue,
  so English stays possible later. Where Dutch Outlook has a word the family knows, use it
  (`screens.md`).
- **Decision 10, actions:** delete, move to a folder, mark read or unread are in version 1.
- **Decision 13, better than Thunderbird:** the working answer in `PLAN.md` section 1.
- **Decision 17, secrets:** DPAPI (`CryptProtectData`, current user); the result in its own file in
  the app's data folder. The hard rule in `CLAUDE.md` is changed to match.
- **Decision 20, candidates in version 1:** C1 (smaller photos), C2 (new-mail notice), C3 (undo
  send), C4 (print), C6 (signature), C7 (all inboxes). C12 (start with Windows) comes with them,
  because Windows notifications only help while the app runs (Claude's addition; say so if it is not
  wanted).
- **Network hard rule:** the proposed wording is accepted and is now in `CLAUDE.md`.
- **Wish button** (Martijn): "Wens of idee" sends Martijn an email from the user's own account.
- **Error reports and logs** (Martijn): errors are emailed to Martijn at once; the full log is sent
  when Martijn asks for it from a distance. By email through the user's own account, no server of
  ours. Design in `PLAN.md` section 5.
- **Updates** (Martijn): automatic, silent, no user action. Published through GitHub. Design in
  `PLAN.md` section 6.
- **Windows notifications** (Martijn): new mail shows a Windows notification. The app keeps running
  next to the clock when its window is closed.
- **Screens** (Martijn): simple and plain for older users. Outlook is their reference point, but it
  is not copied: Outlook is what we are replacing because it is hard to use. `screens.md` says what is
  kept and what is dropped.
- **Decision 1, providers** (Martijn): the inventory is unknown, so support as much as possible.
  Every provider with IMAP and SMTP and a password works the same way; Gmail gets its own sign-in
  and labels; Outlook.com gets Microsoft sign-in if the app registration works (decision 9). The
  inventory is still filled in where people know it (import sources, Windows, antivirus), but it no
  longer blocks phase 1. The spike's real-account checks use the accounts Martijn can reach.
- **Decision 3, identifier:** `tech.mardax.vem`, for the Windows app and the Android package.
  Permanent once installed.
- **Decision 4, repository:** one public GitHub repository holds the source, the releases and
  `log-requests.json`. Nothing private goes into it: keys and the report address are GitHub Actions
  secrets.
- **Decision 6, Tauri or Electron:** Martijn leaves it to Claude Code, on the spike report. Tauri
  unless the spike shows it cannot do the job; the report gives the reasons.
- **Decision 7, mail on the computer:** everything. A full offline copy: headers first, then every
  body in the background, newest first, within Gmail's limits.
- **Decision 8, Google sign-in:** yes, in version 1.
- **Decision 9, Outlook.com and Hotmail:** supported if the Microsoft app registration works (part of
  "support as much as possible"). If it cannot be registered, the app says plainly that it cannot
  open Outlook.com mailboxes.
- **Decision 10, actions:** confirmed again by Martijn.
- **Decision 11, Outlook Express (DBX):** yes, import it. Still an unproven format; phase 3 tests the
  readers on real files first.
- **Decision 12, import over the internet:** no. Phase 6 and the relay are dropped. Old mail comes by
  USB stick (exFAT or NTFS for large files) or from a mailbox.
- **Decision 14, licence, install, signing:** GPL-3.0. Installed per user, without admin rights, so
  updates stay silent (an admin install would ask for permission at every update). Unsigned for now;
  the GPL licence and the public repository keep free signing through SignPath Foundation open.
- **Decision 15, large old mail:** it stays on the computer as a local account in our own store
  (`.eml` files plus the SQLite index, the same as synced mail), so it is searched, tagged and shown
  like the rest. The original import file (the PST or the mail folder) is kept as a copy in the app's
  data folder, so nothing is lost if the conversion missed something; a menu lists these copies with
  their size and can delete them (with one confirmation, since that cannot be undone). This copy is
  on the same disk, so it is not a backup against a broken disk; the export remains for that.
- **Mailbox space** (Martijn asked, given as his answer 16): the app shows how full each mailbox is. Read from
  the server with IMAP `QUOTA` where it is offered; otherwise the used space is added up from the
  message sizes and the limit comes from our provider table when known. Warn at 90% full. The import
  checks it before "Put in my mailbox" (already planned).
- **Decision 19, contacts on several devices:** yes. The phone is paired with the PC once by
  scanning a QR code on the PC, which carries a random secret key (and the account to use, never a
  password). Contacts travel encrypted with that key, as one message in a folder of the user's own
  mailbox ("Vorige Eeuw Mail"). No server of ours; Firebase was considered and not chosen, because it
  would be a server of ours to maintain and would change the hard rules. Design in `features.md`.
  Candidate C13 is chosen.
- **Decision 21, report address:** answered by Martijn. It is kept as the GitHub Actions secret
  `VEM_SUPPORT_ADDRESS` and in Martijn's own notes, never in this public repository. It is an address
  made only for this, and receiving it is set up at Martijn's mail domain (Martijn).
- **Decision 22, Android updates:** the app checks GitHub and shows one "Bijwerken" button that opens
  Android's own install screen.
- **Android backup: off (Martijn, 17 November 2026).** Mail stays on the phone: the app's folder
  goes neither into the Google Drive backup nor to another phone in a phone-to-phone transfer
  (`android:allowBackup="false"` plus exclude-everything rules in `res/xml/data_extraction_rules.xml`
  and `backup_rules.xml`, since some makers keep phone-to-phone transfer on despite `allowBackup`).
  On a new phone each mailbox fetches its mail again; mail imported only into a local folder on the
  phone does not move along.
- **Decision 24, new mail in the background on a phone: option 2 (Martijn, 17 November 2026).**
  An own foreground service of type `specialUse` keeps the mailbox connection open, so new mail
  shows within a minute as on Windows. It is switched on per phone in Instellingen ("Nieuwe mail
  direct melden"), off by default, with a permanent notification while it runs and Android's
  battery-optimisation question once. It starts again after a restart of the phone and after an
  update. The proposal and the facts behind it are in `docs/background-mail.md`.

- **Decision 23, source of the rescue tool: attached (Martijn, 17 November 2026).** `readpst` and
  its DLLs are GPL and LGPL binaries from MSYS2. The release workflow attaches the MSYS2 source
  archive of every package they come from, at exactly the shipped versions, to every release
  (`scripts/rescue-sources.mjs`; 14 archives, about 190 MB, most of it gcc). The installer's
  `rescue\README.txt` names those files. Before, it only pointed to MSYS2's archive, which GPL-2
  section 3(c) allows only for non-commercial distribution.
- **Decision 25, the QR scanner: keep the plugin (Martijn, 17 November 2026).** Every family Android
  phone has Google Play, so the official barcode-scanner plugin (Google ML Kit through Google Play
  services) stays. Its usage uploader to `firebaselogging.googleapis.com` stays removed from the
  manifest. A phone without Google Play cannot read the code; that is accepted.
- **Decision 26, the phone has all mail; heavy work on Windows (Martijn, 17 November 2026).** Files
  from Outlook, Windows Live Mail and Outlook Express are imported on the PC only; on a phone
  "Oude mail ophalen" offers only "Uit een ander postvak". Mail the PC keeps in local folders (it did
  not fit in the mailbox) is copied by the PC to the paired phone over the home Wi-Fi, by itself,
  encrypted with the pairing key (option "PC to phone over Wi-Fi", chosen over "mailbox first" and
  "export file to phone"). The design is `docs/pc-to-phone.md`; the network hard rule in `CLAUDE.md`
  is changed for it.
- **Decision 27, the look: warm paper and one navy (Martijn, 18 November 2026).** Kept simple, but no
  longer a grid of dark lines. The background is the cream of the icon's envelope (`#f6f2ea`), content
  sits on white, and the icon's navy (`#1f4e79`) is the only accent: the main button, unread marks and
  "you are here". Text uses the system font (Segoe UI Variable on Windows 11, Segoe UI on Windows 10,
  Roboto on Android); nothing is downloaded. Areas are told apart by colour, controls keep a clear
  2px edge, and the open mail, Write and the pages are white sheets with round corners (edge to edge
  on a phone). Every text pair is 7:1 or better, control edges and focus 3.9:1 or better. Hover looks
  only where there is a mouse; unread has a dot besides the bold; Windows contrast themes get an
  outline on what is chosen. Tokens and contrast numbers are in `src/ui/styles/base.css`. No dark
  mode: that would be new behaviour.
- **Decision 28, every release build is an update (Martijn, 18 November 2026: "Have it always auto
  update").** The release workflow gives each run its own, higher version, `major.minor.<run number>`
  (`scripts/set-version.mjs`), for the Windows installer and the APK alike. A rebuilt release can no
  longer carry the same number as the installed app and so be skipped. The rest stays as it was:
  a draft first, installed on Martijn's own PC, then published by hand (`CLAUDE.md`, Updates); once
  published, PCs install it by themselves when idle and phones offer "Bijwerken".
- **Decision 29, three more candidates for version 1 (Martijn, 18 November 2026: "C14, C8, C11").**
  Built as phase 5 tasks 11 to 13 (`phases/5-android.md`):
  - **C8, "Ongewenste e-mail".** A button in the reading pane moves the message to its account's
    Ongewenste e-mail folder; inside that folder the button reads "Geen ongewenste e-mail" and moves
    it to Postvak IN. It is an ordinary move, with "Ongedaan maken". The move itself is what tells
    the server: Gmail, Outlook.com and the usual spam filters learn from mail moved into or out of
    the junk folder. No `$Junk` keyword is set, because a keyword reaches the server at once and
    could not be undone. An account without such a folder (mail kept on the PC) shows no button.
  - **C11, invitations.** A message with an invitation (`text/calendar` or an `.ics` file) shows a
    box above the text with what, when (in the device's own time), where and who invites; a
    cancellation says so. No accept or decline buttons, since those send mail and there is no
    calendar (`features.md`, Out). The `.ics` stays in the attachments, to open in a calendar.
  - **C14, backup to a USB stick, Windows only** (the phone keeps no backup, 17 November 2026).
    Instellingen > "Reservekopie maken" writes a folder "Vorige Eeuw Mail reservekopie <date>" on
    the chosen drive: the index, every message file, the kept original import files and a short
    description. Never passwords, tokens, the pairing key or the log. "Reservekopie terugzetten"
    checks a chosen backup, asks once, copies it in and restarts the app. What was there before is
    kept in the data folder as `voor-terugzetten` until the next restore. A restore drops the
    actions still waiting for the server and anything unsent in Postvak UIT, so restoring never
    sends or changes mail. On another PC each mailbox asks for its password once, and the phone is
    paired again.
- **Decision 30, no notice about error reports (Martijn, 19 November 2026: "dat hoef je niet te
  melden ooit").** The bar "Als er iets misgaat, krijgt Martijn daar vanzelf bericht van…" is
  gone. Reports still go to Martijn as before; the Help page keeps the same sentence for whoever
  looks it up. Replaces the earlier rule that the user is told once (CLAUDE.md, `PLAN.md` section 5).
- **Decision 31, an endless message list (Martijn, 19 November 2026: "Voeg infinite scroll
  aan").** Scrolling near the end of a folder loads the next 50 messages by itself. The
  "Meer berichten laden" button stays at the end, for the keyboard.
- **Decision 32, several addresses in one mailbox (Martijn, 19 November 2026: "Several addresses
  in one mailbox", asked for iCloud custom domains).** The mailbox is added as usual; under
  Instellingen > the mailbox > "Andere adressen in dit postvak" the user lists the other addresses
  that arrive in it. Each domain of those addresses, other than the mailbox's own, gets its own
  "Postvak IN <domain>" under that mailbox's Postvak IN: the same server folder, shown filtered on
  To, Cc and the delivery headers (Delivered-To, X-Original-To, X-Delivered-To, Envelope-To,
  X-Envelope-To). The main Postvak IN keeps showing all mail, so nothing can get lost. Write shows a
  "Van" choice when a mailbox has other addresses; a reply starts from the address the mail came to,
  and "Allen beantwoorden" leaves out every own address. The chosen address is both the From header
  and the SMTP envelope sender. No server folders are made or changed. Which delivery header iCloud
  really sets is not yet checked on a real iCloud custom-domain mailbox (Martijn, read-only).
- **Decision 33, a richer Write screen (Martijn, 19 November 2026: "Make the email writer more
  advanced", then chose Formatting, BCC, Dutch spellcheck, Photos in the text).** Write gets a BCC
  field behind "BCC toevoegen" (never in a header that is sent), Dutch spellcheck on the subject and
  the text, simple formatting (bold, italic, underline, a list, larger text, colour) sent as HTML
  with a plain-text copy, and photos placed in the text (inline, `cid:` parts in
  `multipart/related`). Nothing else: no tables, fonts or HTML source.
- **Decision 34, a lighter look (Martijn, 20 November 2026: "lelijk" and "niet gebruiksvriendelijk";
  approved the shown proposal with "Goed, bouw het in").** Replaces the colours and the button edge
  of decision 27; the navy, the system font, 7:1 text and the 44px targets stay. The desk is a cool
  light grey (`#f3f5f8`) instead of cream. Buttons are soft filled shapes (`#e9eef4`) with a
  transparent 2px edge instead of a dark frame; an unavailable button gets a dashed edge; Windows
  contrast themes get every frame back. A small line icon sits next to the word on the main buttons,
  the folders and the message buttons (the word is always there, `docs/screens.md`). The list shows
  a round badge with the sender's initials, name and real address on one line, the subject and the
  first words of the message, so more messages fit. Above an open message Beantwoorden is the navy
  button and the rest are white buttons in one wrapping row. Search is one rounded field with a
  magnifier; where to look is one joined switch. Labels in the folder list are a coloured dot and
  their name. Changed on 21 November 2026 (Martijn: the three buttons next to the box did not look
  like a part of the search): the joined switch is gone; a line under the box, "Zoeken in:" with
  round choices that name the real places, shows as soon as something is typed (`docs/screens.md`).

- **Decision 35, the Write screen complete (Martijn, 23 November 2026: "maak de mail schrijver
  feature complete").** Two things: what `phases/2b-send.md` task 4 asked for and was not built,
  and what a mail writer has that ours lacked. Martijn named no list, so the second part was
  Claude Code's reading; on 26 November 2026 he read the list and said "Klopt, zo is het
  compleet".
  - **From task 4.** Every attachment shows its size, several show their total. "Foto's kleiner
    maken" is asked only when a large photo is attached, with what it saves (C1 said "one question
    when attaching big photos"; it was a tick box that always stood there). A message larger than
    the provider takes is stopped before it leaves: the Write screen warns as soon as the files
    make it too big and Versturen then points at the warning; the core checks the built message
    once more against the exact number. The limit is the `SIZE` line of the provider's own EHLO
    reply, asked without signing in (connect, EHLO, QUIT), kept a week per mailbox. A provider
    that names no limit gives no warning; its refusal still shows as `VEM-SMTP-CMD-02`.
  - **Added.** "Weggooien" at the end of the sheet, away from Versturen and Sluiten: the message
    leaves Concepten and the "Ongedaan maken" bar brings it back, as with Verwijderen (no "are you
    sure?"). A file that is gone says so in its row and stops Versturen. When the writer's own
    words speak of an attachment ("bijlage", "bijgevoegd") and nothing is attached, Versturen asks
    once; this is the one new question, allowed because a sent mail cannot be undone after the
    waiting time. "Contactpersonen" next to Aan, CC and BCC opens a list with a search box: one
    press adds a person, a second takes them out. The arrow keys walk the address suggestions.
    Changing "Van" to another mailbox swaps that mailbox's signature in, only where the old one
    still stands untouched. The cursor starts at Aan for a new message and in the text for a
    reply (not on a phone). Files dropped on the window are attached (Windows). On a phone
    "Bijlage toevoegen" did nothing (the pick screen gives an address, not a path): the picked
    file is now copied into the app's temporary folder and that copy goes along, named after its
    address or, when that holds no name, "bijlage-1.jpg" by its first bytes.
    A picture pasted into the text (a screenshot, a copied photo) goes in like "Foto in de
    tekst": the core redraws it smaller, so pasted text stays plain and nothing else from
    outside gets in (decision 33).
  - **Not part of a mail writer here, by earlier decisions.** Links, tables, fonts and HTML
    source (decision 33: "Nothing else"); a time to send later, rules and encryption
    (`features.md`, Out). Against that list nothing is left to build on the Write screen.
- **Decision 36, a dark look (Martijn, 23 November 2026: "Add darkmode for more modern users").**
  Instellingen > "Weergave": Licht, Donker, or "Zoals Windows is ingesteld" (on a phone "Zoals de
  telefoon is ingesteld"). Licht stays what every install starts with and what an update keeps, so
  no family screen changes unasked. The dark look is the same parts and sizes in other colours
  (`base.css`, `:root[data-theme="dark"]`, every text 7:1 or more); the accent turns from navy into
  a light blue. Three things stay white, on purpose: a mail that brings colours of its own (it was
  made for a white sheet; a mail without any is shown dark), the sheet to write on (what is written
  goes out as it looks there, and black or red letters must show), and paper (Afdrukken prints
  dark on white). The window's own bar follows through Tauri's `setTheme`
  (`core:window:allow-set-theme` in `capabilities/default.json`). This replaces "themes beyond the
  text-size control" in `features.md`, Out; other themes stay out.
- **Decision 37, the first-sender warning only when it is true (Martijn, 23 November 2026, on a
  LinkedIn mail: "wtf nee").** The warning said "u krijgt voor het eerst mail van deze afzender, en
  het gaat over geld of wachtwoorden" on a newsletter from a sender with many earlier mails: it
  looked only at Contactpersonen, and it found "eur" in "Entrepreneur 3x". Now it is given only
  when all of this holds: the sender is not in Contactpersonen, no other message from that address
  is in any mailbox, the message is at most 30 days old, it is no newsletter or list mail
  (`List-Unsubscribe`, `List-Id`, `Precedence: bulk`), and a money or password word stands in it as
  a whole word. "payment" and "crypto" are no longer such words. The other two warnings (a link
  that goes elsewhere, a known name with a strange address) are unchanged.
  **Gone since 26 November 2026.** Asked whether narrow was what he meant, Martijn chose
  "Helemaal weghalen". The app no longer has this warning: not the branch in
  `actions::message_detail`, not the money words, not the sentence in the catalogue. Two warnings
  are left, the link and the known name. A stranger's mail about money shows like any other.

- **Decision 38, agent access over MCP, hidden for Martijn (Martijn, 29 November 2026: "features
  for myself that are hidden behind advanced users menu, like MCP for certain mailadresses").** An
  AI agent may reach the mail of chosen own addresses only; Martijn's case is the webwinkel support
  mail (`martijn@webwinkel.test`, `updates@webwinkel.test`) without `martijn@mardax.tech`. His four
  choices: the filter is **per own address** (mail received at or sent from it, in any folder of
  its mailbox, also when it shares a mailbox with other addresses, decision 32); the permissions
  **Lezen, Concepten maken and Versturen are set per address**; the menu is hidden until the version
  number in Help is **tapped seven times**; the agent connects through a **stdio helper**
  (`vem-mcp.exe` next to the app, no port). Windows only. Design in `agent-access.md`.
  Claude's additions, say so if one is not wanted: Versturen starts off for a new address; the
  helper has no network and no secrets, and a send goes through Postvak UIT of the running app (undo
  send included) with a Windows notification; only addresses the app already knows can be listed;
  local folders are left out; out-of-scope messages answer "not found". This adds an exception to
  the network hard rule (mail read by the agent goes to the agent's model provider); `CLAUDE.md` is
  changed to match.

- **Decision 39, newsletters and mailing lists (Martijn, 30 November 2026: "automatically detect
  mailing list, add option to separate it into its own folder/group and unsubscribing/hiding/deleting
  all mails").** List mail is recognised by its headers (`List-Id`, else `List-Unsubscribe` or
  `Precedence: bulk`) and gathered per mailbox under "Nieuwsbrieven". His four choices:
  **where a list goes is chosen per list**: in Postvak IN (the start), apart in the app only, or apart
  in a "Nieuwsbrieven" folder on the server too, which its new mail follows; **"Afmelden" sends the
  RFC 8058 one-click request itself** when the provider checked the sender's signature, else a
  message through Postvak UIT, else the sender's page in the browser; **"Verbergen" is "Stil"**:
  out of Postvak IN, not counted as unread, no notification, still under Nieuwsbrieven; **"Alles
  verwijderen" sends all of a list's mail to Verwijderde items with undo, and can also delete its new
  mail from then on**. Design in `mailing-lists.md`.
  Claude's additions, say so if one is not wanted: the one-click request only when the verdict in
  the topmost `Authentication-Results` is the mailbox's own provider's (`screens.md`, Safety) and the
  signature signs both list headers; every way of unsubscribing is said first in a question; the web
  page is not marked as done; undoing "Alles verwijderen" also turns "delete new mail" off; the
  choices live on this device only; the server folder is named "Nieuwsbrieven" and one of that name
  is used as it is; two new error codes, `VEM-LIST-UNSUB-01` and `-02`. The two choices that act on
  mail by themselves are the only rules in the app, one per list; `features.md` keeps general rules
  and filters out. The network rule in `CLAUDE.md` gains the sender's website for the one-click
  request.

- **Decision 40, looking on the PC for mail settings (Martijn, 23 December 2026: "Easy importing (I
  want it to scan the pc for mail settings and import them)").** "Postvak toevoegen" offers the
  addresses that Outlook, the new Outlook, Windows Live Mail, Windows Mail and Outlook Express use on
  this PC, takes over their settings, and then offers the old mail. Design in `pc-scan.md`.
  Claude's choices, say so if one is wrong: **saved passwords are not read**, so each password is
  typed once; **Thunderbird is not searched**, because Martijn excluded it on 16 November 2026; the
  old program's servers come after our own table, autoconfig and ISPDB; an unknown host is still
  confirmed by the user; the user name shows only after a refused login; after the first mailbox a
  step names what is left to bring over, and only when there is something.

- **Decision 41, a code that downloads the app (Martijn, 23 December 2026: "On the phone koppelen
  menu, I want a QR code that I can scan that downloads the apk on android").** "Telefoon koppelen"
  on the PC shows a code with the fixed address of the newest APK on GitHub, for the phone's own
  camera. Claude's choices: one code on screen at a time, so nobody scans the wrong one; once a
  phone is linked the code sits behind "Code voor de app tonen"; the page says it does not work on
  an iPhone. The PC app itself contacts nothing for it.

- **Decision 42, an app for Martijn's own iPhone (Martijn, 23 December 2026: "Can you create a ios
  app and install it to my phone that I connected via usb?", "Free method to my phone").** It replaces
  "no iPhone" for his own phone only. Signed with his free Apple account, so it is renewed over the
  cable every 7 days; no store, nothing in a release. Built on the Windows PC with the tools he already
  had for Tessa (his correction: Claude had said it needs a Mac). Claude's choices: no update check on
  an iPhone, "Nieuwe mail direct melden" is hidden there, attachments open in Apple's viewer, and the
  mail stays out of iCloud backups. Mail kept on the PC does not reach an iPhone. See `iphone.md`.

- **Decision 43, settings per mailbox at the mailbox, and linking first on a phone (Martijn, 23
  December 2026: "Ik wil instellingen per postvak als instellingen icoon bij het postvak. Globale
  instellingen globaal houden", "Waarom zie ik dat scherm, wat als ik gewoon mijn pc wil
  koppelen", "Ik wil Geavanceerd verbergen").** A gear next to each mailbox opens the page of that
  mailbox; Instellingen holds only what counts for the whole app. A new phone offers "Koppelen met
  mijn computer" before it asks for an address: the PC's code now also names the mailboxes, so only
  the password is typed. "Geavanceerd" has a button to hide itself; hiding does not switch agent
  access off. Claude's choice: **no password is in the code**, because a hard rule keeps passwords
  off the way between PC and phone; changing that is Martijn's.

- **Decision 44, Write like classic Outlook, photos dragged into the text (Martijn, 23 December 2026:
  "Ik wil foto's erin kunnen slepen en tussen de tekst willen plaatsen. Foto in de tekst knop mag
  weg", "Meer dit idee" with a picture of Outlook's window).** Replaces the button of decision 33.
  Rules in `screens.md`. Claude's choices: the toolbar keeps words instead of Outlook's bare icons,
  CC is always there, and on a phone, where nothing can be dragged in, a photo is pasted or attached.

## Open

Decision 6 is made (Tauri stays; see "Build choices" below).

- **iPhones of the family?** The iPhone app of decision 42 is for Martijn's own phone. For others it
  takes Apple's paid developer programme (99 euros a year) and TestFlight. Nobody asked for it yet.

## Build choices (16 November 2026, Claude Code; Martijn may overrule any of them)

Made while building phases 1 to 4. None of them changes a hard rule; each is easy to reverse.

- **Decision 6, stack:** Tauri 2 stays. The build proves it: IMAP, SMTP, sync, search, import and the
  shell all run in Rust under Tauri 2.12, and the GreenMail tests pass end to end. The Electron
  fallback is not needed.
- **Own SMTP client instead of `lettre`.** About 400 lines in `vem-core/src/smtp.rs`. It keeps the
  server's exact reply for the error box (`errors.md`), uses the same rustls connection with the
  system certificate store as IMAP, stops when a required STARTTLS is missing, and speaks
  XOAUTH2 for Google and Microsoft. Tested against a fake server and GreenMail.
- **MX and SRV lookup built (17 November 2026; replaces "No MX or SRV lookup yet").** After
  autoconfig and ISPDB: the provider behind the first MX host (our table, Google Workspace mapped to
  Gmail, else ISPDB for the MX host's domain), then SRV records (RFC 6186, implicit TLS first). DNS
  goes through `hickory-resolver` with the system's DNS settings. Hosts from DNS outside the user's
  own domain always get the confirmation screen.
- **Rescue tool: `readpst` (17 November 2026).** libpst is GPL-2.0-or-later, so it can ship beside
  the GPL-3.0 app (decision 14). It writes `.eml` files in folders, which the existing folder reader
  takes; `pffexport` writes its own folder format and would need a new reader. The app looks for
  `rescue\readpst.exe` next to itself and offers rescue mode only when it is there.
- **readpst comes from MSYS2 (17 November 2026; Martijn said yes to installing it).** libpst has no
  official Windows build, so MSYS2's `mingw-w64-ucrt-x86_64-libpst` (0.6.76.r78) is used unchanged.
  `scripts/rescue-tool.mjs` copies `readpst.exe`, the 18 DLLs it loads (found with `ldd`) and the
  licence files of their 14 packages into `src-tauri/rescue/`. `bundle.resources` installs that
  folder as `rescue\` next to the app; the installer grows from 5.8 to 9.5 MB. The release workflow
  installs the package with `msys2/setup-msys2` and stops when the tool is missing. `readpst` opens
  files through the ANSI code page, so it runs inside its scratch folder with plain names only (it
  failed under a folder named "Łucja"). The README beside it points to MSYS2's source archive for
  the exact versions; see open question 23.
- **outlook-pst is vendored and patched (17 November 2026).** Importing four real public PST files
  showed `outlook-pst` 1.2.0 refusing almost every real message (a missing `PtypObject` type arm, an
  over-strict heap free-count check, distribution lists with no sub-node tree, a missing attachment
  method, embedded-message nodes looked up in the wrong tree, and a double file-lock dead-lock). The
  crate is copied under `vendor/outlook-pst` and redirected with `[patch.crates-io]`; the six
  changes are each marked `vem patch` and listed in `vendor/outlook-pst/VEM-PATCHES.md`, and every
  one only makes the reader accept a file it refused. With them both readers import the four files
  whole. Drop the folder and the patch when an upstream release carries these fixes. This keeps
  `outlook-pst` as the first PST reader (decision in `PLAN.md`), with `readpst` the backup.
- **PST password (17 November 2026).** The content of a protected PST is not encrypted; the file
  only keeps a CRC-32 of the password. The app still asks for it and checks it before reading, out
  of respect for whoever set it. The password is not kept or logged.
- **Sign-in on Android (17 November 2026, phase 5 task 3).** Address and password work as on
  Windows. Gmail on a phone takes an **app password**: Google blocks the loopback redirect for apps
  on Android and wants its own Android library there, tied to the package name and signing key, so
  the app password is the simpler route that works (Google still offers app passwords to accounts
  with 2-step verification). Microsoft keeps the browser sign-in with `http://localhost`, which its
  identity platform accepts from any public client; Outlook.com has no app passwords for IMAP any
  more. The page the browser shows afterwards says to open the app again. Not yet tried with real
  Google or Microsoft accounts on a real phone (needs Martijn's client ids).
- **Android updates (17 November 2026, phase 5 task 8).** The release carries
  `vorige-eeuw-mail.apk` and `android.json` (version, notes, address, signature) next to
  `latest.json`. The app downloads only from `https://github.com/`, checks the APK with the same
  updater key as Windows (minisign) and then opens Android's own install screen; Android asks the
  person, as decision 22 says. The APK itself is signed with a separate Android key kept in the
  Actions secrets and Martijn's backup.
- **What is new comes from `release-notes.md` (17 November 2026).** Both update files are written
  when the release workflow runs, so the text is committed with the version number instead of
  typed into the draft afterwards.
- **Pairing the phone (17 November 2026, phase 5 task 9).** The phone reads the PC's QR code with
  Tauri's official barcode-scanner plugin in its "windowed" mode: the camera picture shows behind a
  see-through page that keeps our own hint and a big Stoppen button (the plugin's own full-screen
  mode has no way back for someone who does not know Android's back gesture). The code's mailbox
  must already be on the phone; the phone links the mailbox with the same address
  (VEM-PAIR-FIND-01 names it otherwise) and anything that is not our code gives VEM-PAIR-READ-01.
  The key is sealed with the Keystore key like a password. Stoppen stops the camera again after
  1.5, 5 and 10 seconds, because the plugin can switch the camera on after an early Stoppen.
- **Contact changes always move forward in time.** A contact saved or deleted gets a change time
  of at least the previous one plus one second, so a change on a device whose clock runs behind,
  or in the same second as the other device's, is not lost to "newest wins".
- **New mail in the background on a phone (decision 24), how it is built** (17 November 2026).
  The service runs in its own process (`:mail`) with the Rust core started without Tauri, and only
  one process works on the mailboxes at a time, settled by two lock files in the data folder; the
  app's process works only while its screen is visible. On a phone the app's process now ends
  with its screen (it no longer stays alive as on Windows), which also avoids Tauri's white page
  after reopening. The alarm is inexact (`setAndAllowWhileIdle`, about every 15 minutes), so no
  exact-alarm permission is asked. Details and what was tested: `background-mail.md`.
- **The contacts folder is hidden** from the folder list on every device (as `sync.md` says);
  the folder list on screen is read again whenever a folder comes or goes on the server.
- **Drafts stay on this computer.** "Opslaan" keeps the draft in the local index (in the account's
  Concepten folder, or "Op deze computer" when there is none; "Op deze telefoon" on a phone) and
  does not append it to the server.
  Fewer writes to the mailbox, and no half-written draft on the phone.
- **Moves and deletes wait 125 seconds before they reach the server** (the undo time plus 5 s), so
  "Ongedaan maken" never needs the server. Sync skips messages with a waiting move.
- **Error reports wait in a local queue** when sending fails, and go out with the next working
  connection. Still one report per code per day, at most ten a day.
- **mbox import** is built next to PST, DBX, EML and Windows Live Mail, because it costs little and
  covers exports from Gmail Takeout and other programs. It also reads a Thunderbird folder tree.
  Thunderbird stays excluded as a *source we look for*; the app never searches for it.
  **Martijn: keep it (18 November 2026).**
- **Release builds unwind on a panic instead of aborting**, so a damaged PST that trips the
  `outlook-pst` crate ends that import with an error, not the whole app.
- **The app icon** is a white envelope on dark blue (`assets/icon.svg`). Martijn: keep it (18 November 2026).
- **Screen changes from the UX review:** Contactpersonen sits in the top bar (no longer under Meer
  mappen), and Afsluiten moved from the top bar to the bottom of Instellingen (the icon next to the
  clock keeps it too). The list of skipped import folders is copied with "Lijst kopiëren", because
  the app has no command to save a file. Martijn may want these placed differently.
- **Second design review (17 November 2026, ux-engine, all screens, Windows and phone).** Changes
  that alter what the user sees: on a phone the open message shows who wrote it before the buttons,
  the buttons two by two, and no Afdrukken (Android has no print dialog behind it); Android's back
  key does what the screen's own Terug does (and nothing while a contact is being edited, so typed
  text is never lost); in "Klopt dit?" for an unknown server, "Nee, stoppen" comes first and
  neither answer is the big blue button; a typed label name is made when Klaar is pressed; a
  signature is saved when the field is left; a setting that could not be stored springs back.
- **`tauri-plugin-fs` in the shell (17 November 2026).** "Opslaan" of an attachment on Android
  gets a `content://` address from the save screen, which plain file writing cannot open, so the
  file was silently not written. The fs plugin opens such an address; the screens get no fs
  permission, only the Rust command uses it.

## Hard-rule changes P1–P3 (accepted 16 November 2026)

A consistency review found three places where the hard rules and the plan did not fit together.
Martijn accepted all three; they are now in `CLAUDE.md`.

| # | Rule | Problem | Change made |
| --- | --- | --- | --- |
| P1 | Errors: "never rewrite a server reply" vs Network: the only addresses in a report are the sender's and Martijn's | A reply such as `550 5.1.1 <someone@example.nl>: Recipient address rejected` contains a third person's address. Both rules cannot hold for the emailed report | Add to the Errors rule: "On screen and in 'Kopiëren voor Martijn' the reply is exact. In the emailed report and in logs every address other than the sender's and Martijn's is replaced by `<adres>`; nothing else in the reply changes." |
| P2 | Network: "Besides mail servers, the app contacts only GitHub … and a remote image's server" | The plan also needs the settings lookup (the domain's autoconfig host, Thunderbird's ISPDB, DNS), Google's and Microsoft's sign-in pages, and the WebView2 installer | Add: "…, the settings lookup (the domain's autoconfig host, Thunderbird's ISPDB, DNS), Google's and Microsoft's sign-in pages when the user signs in that way, and Microsoft's WebView2 installer. Anything else is added here first." |
| P3 | Updates: idle means "no message being written, no import running" | The plan also waits for a send in progress | Add "or send": "no message being written, no import or send running" |

## Log

| Date | Decision |
| --- | --- |
| 2026-11-16 | Folder set up for Claude Code from the plan doc and its two reviews |
| 2026-11-16 | Research pass: plan corrected and extended (`research.md`); decisions 14–18 added |
| 2026-11-16 | Search must be fast globally, per mailbox and per folder (Martijn) |
| 2026-11-16 | Tags/labels and contacts in version 1 (Martijn); candidate features listed in `features.md`; decisions 19 and 20 added |
| 2026-11-16 | All research proposals accepted; decisions 2, 5, 10, 13, 17, 20 answered; network hard rule changed (Martijn) |
| 2026-11-16 | Wish button, error reports by email, remote log requests, silent updates through GitHub, Windows notifications, Outlook as reference point (Martijn); decisions 21 and 22 added; decision 4 narrowed to public or private |
| 2026-11-16 | Consistency review: docs fixed; three hard-rule changes proposed (P1–P3) |
| 2026-11-16 | P1–P3 accepted and applied to `CLAUDE.md` (Martijn) |
| 2026-11-16 | Decisions 1, 3, 4, 6–12, 14–16, 19, 21, 22 answered (Martijn); phase 6 dropped |
| 2026-11-16 | Build choices recorded: stack confirmed (decision 6), own SMTP client, no MX/SRV yet, local drafts, delayed server moves, report queue, mbox import, unwind on panic |
| 2026-11-17 | MX/SRV lookup built; readpst chosen as rescue tool; PST password checked |
| 2026-11-17 | readpst from MSYS2 bundled in the installer (Martijn said yes to installing it); question 23 added |
| 2026-11-17 | Four real public PSTs imported; outlook-pst vendored and patched (six fixes) so it reads them; PST password check verified on a real protected file |
| 2026-11-17 | Android backup off: mail stays on the phone, no Google Drive backup and no phone-to-phone transfer (Martijn) |
| 2026-11-16 | Screen changes from the UX review recorded under Build choices: Contactpersonen in the top bar, Afsluiten in Instellingen, Lijst kopiëren |
| 2026-11-17 | Second design review recorded under Build choices; `tauri-plugin-fs` for saving attachments on Android; question 26 (import on a phone) added |
| 2026-11-18 | Decision 27: the new look (warm paper, one navy, system font, white sheets), Martijn's yes to the design proposal |
| 2026-11-18 | Decision 28: the release workflow numbers every build itself, so each one is an update |
| 2026-11-18 | Build choices kept: mbox import and the envelope icon (Martijn) |
| 2026-11-18 | Decision 29: C8 (Ongewenste e-mail), C11 (invitations) and C14 (backup to USB) chosen (Martijn) |
| 2026-11-19 | Decision 30: no notice about error reports; Help keeps the sentence (Martijn) |
| 2026-11-19 | Decision 31: the message list loads on by itself while scrolling (Martijn) |
| 2026-11-19 | Decision 32: several addresses in one mailbox, a Postvak IN per domain (Martijn) |
| 2026-11-19 | Decision 33: Write gets formatting, BCC, Dutch spellcheck and photos in the text (Martijn) |
| 2026-11-20 | Decision 34: a lighter look with icons, soft buttons and a fuller message list (Martijn) |
| 2026-11-23 | Decision 35: the Write screen complete (Martijn); which parts that means is Claude Code's reading |
| 2026-11-23 | Decision 36: a dark look, chosen under Instellingen > Weergave; light stays the start (Martijn) |
| 2026-11-23 | Decision 37: the first-sender warning only when it is true (Martijn's "wtf nee"); narrowed or gone is open |
| 2026-11-26 | Decision 37 closed: the first-sender warning is gone altogether (Martijn: "Helemaal weghalen") |
| 2026-11-26 | Decision 35: Martijn confirmed the list of what "complete" means ("Klopt, zo is het compleet") |
| 2026-11-29 | Decision 38: agent access over MCP for chosen own addresses, behind a hidden menu (Martijn) |
| 2026-11-30 | Decision 39: newsletters recognised and gathered; per list apart (app or server), Stil, Alles verwijderen (also new mail) and Afmelden (one-click when checked) (Martijn) |
| 2026-12-23 | Decision 40: the setup screen looks on the PC for the addresses and settings of other mail programs (Martijn); saved passwords stay unread and Thunderbird unsearched (Claude Code's reading) |
| 2026-12-23 | Decision 41: "Telefoon koppelen" shows a code that downloads the Android app (Martijn) |
| 2026-12-23 | Decision 42: an app for Martijn's own iPhone, signed for free, built in WSL (Martijn) |
| 2026-12-23 | Decision 43: settings per mailbox behind a gear at the mailbox; a new phone offers linking with the PC first; Geavanceerd can be hidden with a button (Martijn) |
| 2026-12-23 | Decision 44: Write laid out like classic Outlook; photos are dragged into the text, the button is gone (Martijn) |
