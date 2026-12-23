# Phase 5 — Android app

**Proves:** the same code runs as an APK on the family's phones.

**Before starting:** decisions 19 and 22 were answered on 16 November 2026. Find out which family
phones are Android. iPhones cannot take an APK. Tauri's
mobile support is behind its desktop support; check the current plugin list for each feature below.

## Tasks

1. **Build the APK** from the same code, signed with our own key (`--apk`, split per ABI for smaller
   files). **(Martijn)** Back up that key: an update signed with another key will not install.
2. **Screens for a phone.** The same screens laid out for a small touch screen, by `../screens.md`.
   Test on a real phone; the web view differs from the one on Windows. On Android Tauri cannot tell
   a frame's requests from the window's, so the hostile HTML set must pass again here.
3. **Sign-in on Android.** Address and password as on Windows. For Gmail either an Android-type
   Google client (tied to package name and signing key, with its own redirect flow) or an app
   password. Pick the simpler one that works and record it.
4. **TLS.** `rustls-platform-verifier`'s Android part: the Kotlin component, the ProGuard rule and
   the init call with the app's context.
5. **Secrets.** Stored through Android's keystore (for example the `keyring` Android store).
6. **Search.** The same three levels and the same speed target as on Windows, measured on the
   slowest family phone.
7. **New mail in the background.** This needs a foreground service and is a separate design. Write
   a short proposal and ask Martijn before building it. Checking when the app opens is the baseline.
   The only Tauri plugin found for it is a young community one; weigh that in the proposal.
8. **Sharing and updates.** Android never installs an app update silently from outside a store.
   Build the "Bijwerken" button of decision 22: the app checks GitHub and opens Android's own
   install screen, and write the steps for the family. Error reports and log requests work as on Windows.
   Google's developer check reaches all countries in 2027; until then sideloading works as today.
   **(Martijn)** Before then, register the free limited-distribution account (two-step verification
   and a Google payments profile; up to 50 devices per Google's guide) and add each family phone.
   Without it, each phone needs Android's advanced flow once; if that is switched off later, updates
   fail.

9. **Contacts on the phone** (decision 19). "Telefoon koppelen" on the PC shows a QR code; the
   phone scans it, keeps the key in Android's keystore, and syncs contacts through the mailbox folder
   of `../sync.md`. "Koppeling verbreken" on the PC makes a new key. Test on a throwaway account.

10. **Mail kept on the PC, also on the phone** (decision 26, `../pc-to-phone.md`). The PC finds the
    paired phone on the home Wi-Fi with a sealed UDP broadcast and copies its local folders to it,
    by itself; the phone's copy follows the PC (moves, read, star, deletions). On the phone "Oude
    mail ophalen" offers only "Uit een ander postvak".

Added on 18 November 2026 (decision 29), for Windows and the phone alike unless said otherwise:

11. **"Ongewenste e-mail" (C8).** The reading-pane button that moves a message to the account's junk
    folder, and "Geen ongewenste e-mail" back to Postvak IN, with "Ongedaan maken".
12. **Invitations shown readably (C11).** What, when, where and who invites, above the text.
13. **Backup to a USB stick (C14), Windows only.** "Reservekopie maken" and "Reservekopie
    terugzetten" in Instellingen, with progress and "Stoppen"; no secrets in the backup.

Added on 19 November 2026 at Martijn's request:

14. **Several addresses in one mailbox (decision 32).** "Andere adressen in dit postvak" in
    Instellingen, a "Postvak IN <domain>" per other domain, the "Van" choice in Write, and a reply
    from the address the mail came to.
15. **A richer Write screen (decision 33).** BCC, Dutch spellcheck, simple formatting and photos in
    the text.

Added on 29 November 2026 (decision 38), Windows only:

16. **Agent access over MCP (`../agent-access.md`).** The hidden "Geavanceerd" menu (seven taps on
    the version in Help), the address list with Lezen, Concepten maken and Versturen, the scope
    filter in `vem-core` (`agent` module), the stdio helper `vem-mcp.exe` in the installer, and
    "Instellingen voor Claude kopiëren".

Added on 30 November 2026 (decision 39):

17. **Nieuwsbrieven (`../mailing-lists.md`).** List mail recognised by its headers and gathered per
    mailbox; per list: where it shows (Postvak IN, apart in the app, apart on the server in
    "Nieuwsbrieven"), Stil, Alles verwijderen (also new mail) and Afmelden (one-click, by mail or
    the web page); the line above an open newsletter; an older index looked at in the background.

Added on 23 December 2026 (decision 40), Windows only:

18. **Addresses and settings from other mail programs (`../pc-scan.md`).** The scan in `vem-core`
    (`pcscan`), its step in the settings lookup, the found addresses in "Postvak toevoegen", the step
    after adding, the user name after a refused login. With it: a first fetch brings the newest mail
    first and goes on after a break; old PST files are found through Outlook's own profile.

## Exit criteria

- [ ] The APK installs on each Android phone in the inventory
- [ ] Reading, searching and sending work on a phone
- [x] The hostile HTML set passes on Android (emulator, 17 November 2026: nothing ran, loaded or
      reached the log servers; remote pictures only after "Afbeeldingen tonen"; a web link opens the
      browser, `mailto:` opens Write with address and subject)
- [ ] An update APK installs over the old one and keeps the accounts
- [ ] The Android signing key is backed up
- [ ] A contact added on the PC shows on the paired phone, and one changed on the phone shows on
      the PC
- [ ] Old mail kept only on the PC shows on the paired phone on the same Wi-Fi, without a firewall
      question on the PC (Martijn's PC and a family phone)
- [ ] A message marked "Ongewenste e-mail" lands in the junk folder on the server too, and back
      with "Geen ongewenste e-mail"
- [ ] An invitation from Outlook and one from Google Agenda show the right day, time and place
- [ ] A backup made on one PC is restored on another; the mail, labels, contacts and settings are
      there, and only the passwords are asked again
- [ ] Mail sent to an own domain at iCloud shows in that domain's Postvak IN on a real iCloud
      mailbox (checked read-only), and a reply goes out from that address
- [ ] A formatted message with a photo in the text arrives readable in Outlook, Gmail and on a
      phone, and BCC addresses are not visible to the other receivers
- [ ] On a Dutch family PC the spellcheck underlines misspelt Dutch words and leaves correct ones
      alone (WebView2 follows the Windows language)
- [x] The changes of 23 November 2026 build and pass on Windows (`cargo test`, clippy, the
      GreenMail suite, the screen tests). 26 November 2026, `target\claude-check\check.cmd`:
      core 217, every GreenMail suite (the engine suite three times on one server), clippy,
      shell 6, the Android lint, typecheck, 232 screen tests and the build, all "exit 0". The
      first run that day met an older fault in "Uit een ander postvak", fixed before this one
      (`docs/PROGRESS.md`)
- [ ] A message larger than the provider's limit is stopped on the Write screen with the warning,
      on a real Solcon and a real Gmail mailbox (decision 35; the limit comes from the server)
- [ ] Files dropped on the Write window on Windows are attached; on a phone a picked photo and a
      picked PDF go along and arrive with a usable name (decision 35; never run on a phone)
- [ ] The dark look in the real window on Windows, the window's own bar included, and on a phone;
      Afdrukken from the dark look prints dark on white (decision 36)
- [ ] The LinkedIn mail of 23 November 2026 shows no letters down its left side (the
      first-sender warning it also showed is gone from the app, decision 37)
- [x] The scope filter returns nothing outside the listed addresses: tests in `vem-core` with a
      mailbox that holds a listed and an unlisted address, across Postvak IN, Verzonden items,
      Concepten and a thread that mixes both (decision 38). 29 November 2026, on Linux:
      `agent::tests` (9: To, Cc, Delivered-To, sent, an archive folder, look-alike addresses,
      another mailbox, a hidden message, full-text search, threads, replies) and
      `crates/vem-mcp/tests/stdio.rs`, which runs the real program and tries every message id
- [x] With "Agent-toegang" off the helper refuses to start; with Concepten maken or Versturen off,
      that tool answers with a refusal and changes nothing (decision 38). 29 November 2026, the
      same tests, on Linux
- [x] The changes of 29 November 2026 (decision 38) build and pass on Windows:
      `target\claude-check-38\check.cmd`, ending with an installer that holds `vem-mcp.exe`.
      29 November 2026 evening, every step exit 0; 30 November 2026 07:22, after "Gevonden in uw
      mail", steps 1 to 9 exit 0 and the installer step stopped on a `vem.exe` in use
- [ ] Claude Desktop or Claude Code on Martijn's PC, set up with "Instellingen voor Claude
      kopiëren", finds webwinkel support mail and does not find a known mardax.tech message
      (Martijn, read-only first)
- [ ] A send by the agent shows in Postvak UIT with "Ongedaan maken", with the Windows
      notification, and arrives from the chosen address (Martijn, to an own address)
- [x] A list set apart on the server lands in "Nieuwsbrieven" there, its new mail follows, and
      "Alles verwijderen" with new mail too sends all of it to Verwijderde items (decision 39).
      30 November 2026, on Linux against GreenMail: `tests/lists_greenmail.rs`; recognition, the
      counts, Stil, the one-click check and unsubscribing by mail in `parse`, `store::lists`,
      `lists` and `engine` tests; the screens in `src/ui/mail/lists/Newsletters.test.tsx`
- [x] The changes of 30 November 2026 (decision 39) build and pass on Windows:
      `target\claude-check-39\check.cmd`. 23 December 2026: steps 1 to 9 exit 0; the installer step
      stopped on the built app being open
- [ ] On Martijn's own Solcon and Gmail mailboxes (read-only first): newsletters are found, a
      known personal mail is not, and an older index gets its lists in the background
- [ ] "Apart, ook op de server" on a real Solcon mailbox makes "Nieuwsbrieven" there and moves the
      list's mail; webmail shows it; "In Postvak IN" moves it back (a throwaway list or test address)
- [ ] "Afmelden" with one click on a real Gmail newsletter (and the mail way on another) ends the
      subscription; on Solcon it offers mail or the web page when Solcon writes no verdict
- [x] The scan reads made-up Outlook, Live Mail, Outlook Express and new Outlook settings, takes no
      password, and offers each address once (decision 40). 23 December 2026: `pcscan` and `lookup`
      tests, the registry part against a temporary key; the screens in `FoundAccounts.test.tsx`; on
      this PC it found the new Outlook's address and one PST in about 20 ms
- [x] A first fetch shows the newest mail first, goes on after a break without doubles, and
      announces none of it as new. 23 December 2026, GreenMail: `tests/greenmail.rs`
- [x] The same in a real Windows window, with made-up Live Mail files and GreenMail: add, first
      fetch, import, send, restart. 23 December 2026, a separate copy with its own data folder
- [ ] On a family PC with Outlook or Windows Live Mail: the address shows, "Toevoegen" and the
      password are enough, and the old mail is offered afterwards
