# The iPhone app

For Martijn's own iPhone only (decision 42, 23 December 2026). It is the same app as on Android, in a
thin Swift shell, built on the Windows PC in WSL. No Mac is needed: `xtool` with Apple's SDK does
what Xcode does. The same tools build the Tessa recorder.

## Building and installing

The iPhone is on the USB cable and unlocked.

    node scripts/iphone.mjs 0.1.8 --install      build and put it on the phone
    node scripts/iphone.mjs --install-only       the last build again

- **Every 7 days** the free signature runs out and the app no longer opens. The second command renews
  it. The mail, the settings and the passwords on the phone stay.
- A free Apple account holds three apps of its own on one phone at a time.
- The version number is only what Help shows. An iPhone gets no updates by itself: a new version is a
  new build over the cable.

## Once (Martijn)

1. WSL has Rust with the target `aarch64-apple-ios`, Swift, `libimobiledevice-utils` and xtool, and
   `xtool setup` was done with an Apple account and `Xcode.xip`. The Tessa runbook describes the last
   three. The Apple password is typed into xtool by Martijn, never by a script or by Claude Code.
   xtool must be 1.26.0 or later; older ones stop at "Provisioning" without a device token. It stands
   beside the older one as `~/.local/bin/xtool-1.26.0`, and the install script takes the newest there.
   It asks `ani.sidestore.io` for that token, which sees an Apple device identifier, never the password.
   When Apple says "Your session has expired", Martijn signs in again:
   `~/.local/bin/xtool-1.26.0 auth login --mode password`.
2. Windows has Apple's driver (iTunes or Apple Devices), and the phone trusts this PC.
3. WSL reaches the phone through that driver, by one port. `scripts/iphone-install.sh` prints the
   `netsh interface portproxy` command when the port is not open; it needs an administrator.
4. On the phone: Instellingen > Privacy en beveiliging > Ontwikkelaarsmodus on; after the first
   install, Instellingen > Algemeen > VPN- en apparaatbeheer > the own Apple account > Vertrouw.

## How it is put together

- `iphone/` holds the Swift package: the start (`App.swift`), Apple's file viewer for attachments
  (`Files.swift`) and a little extra time to send (`FinishSending.swift`).
- `scripts/iphone.sh` builds the Rust side as a static library, then copies `iphone/` to
  `~/.cache/vem-iphone` in WSL together with the Swift halves of Tauri and its plugins, from the
  crates Cargo downloaded, so both halves always have the same version. xtool builds the app there.
- `cargo tauri ios` is not used: it runs on a Mac only.

## What differs from Android

| | iPhone |
| --- | --- |
| Passwords | sealed with a key in the Keychain, readable after the first unlock, on this phone only |
| New mail with the app closed | no: iOS stops an app that is not in front. "Nieuwe mail direct melden" is not shown |
| Back in front | looks for new mail and sends what waits at once |
| Sending | after leaving the app iOS gives about half a minute, enough for the time to take a message back |
| Attachments | open in Apple's viewer inside the app; its share button saves them |
| Adding photos | an own button "Foto's toevoegen", because Apple keeps photos apart from files. A photo in Apple's own format (HEIC) goes along as a JPEG, without the place where it was taken |
| Attachments of a message kept in Concepten | iOS may empty the app's temporary folder. The Write screen then says that the file is not there and must be added again. A message already sent or in Postvak UIT is not touched by it |
| A tap on a notification | opens the app, not yet the message itself |
| Sign-in at Google and Microsoft | the page opens inside the app. Only in a build that has the client ids (`docs/release.md`) |
| Mail kept on the PC (decision 26) | does not come over: the PC finds the phone with a UDP broadcast, and iOS gives those only to paid developers with Apple's permission |
| Backup | the mail is kept out of iCloud and computer backups, like on Android |
