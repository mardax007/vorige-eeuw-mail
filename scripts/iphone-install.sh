#!/usr/bin/env bash
# Signs the built iPhone app with the Apple account xtool is signed in with, and puts it on the
# iPhone on the USB cable (docs/iphone.md). The cable is Windows', so WSL reaches the phone through
# Apple's service there, by the port that `netsh interface portproxy` opens for WSL.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
ipa="$repo/target/iphone/vorige-eeuw-mail.ipa"
export PATH="$HOME/.local/bin:$PATH"
[ -f "$ipa" ] || { echo "No app yet: node scripts/iphone.mjs" >&2; exit 1; }

windows="$(ip route show default | awk '{print $3; exit}')"
export USBMUXD_SOCKET_ADDRESS="$windows:27015"
if [ -z "$(timeout 15 idevice_id -l 2> /dev/null)" ]; then
  echo "No iPhone found. Is it on the cable, unlocked, and does it trust this computer?" >&2
  echo "If so, open the port once, in an administrator PowerShell:" >&2
  echo "  netsh interface portproxy add v4tov4 listenaddress=$windows listenport=27015 connectaddress=127.0.0.1 connectport=27015" >&2
  exit 1
fi

# 1.26.0 or later: older ones cannot get the device token Apple asks for (docs/iphone.md). It may
# stand beside another xtool as ~/.local/bin/xtool-<version>.
xtool="$(find "$HOME/.local/bin" -maxdepth 1 -name 'xtool-*' | sort -V | tail -n 1)"
"${xtool:-xtool}" install --usb "$ipa"
