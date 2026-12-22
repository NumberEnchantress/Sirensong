#!/usr/bin/env bash
# Signs a release's checksums.txt with Sirensong's update key and checks it.
#
#     SIRENSONG_UPDATE_SIGNING_KEY=<PKCS#8 PEM> bash packaging/sign-checksums.sh CHECKSUMS PUBLIC_HEX
#
# Writes CHECKSUMS.sig: the raw 64-byte Ed25519 signature of CHECKSUMS'
# exact bytes, which fastframe-update checks against the public key built
# into the app (PUBLIC_HEX, assets/update-public-key.hex). Refuses a
# placeholder public key, a private key whose public half is not PUBLIC_HEX,
# and a manifest whose files don't match it. Needs OpenSSL 3.
set -euo pipefail

checksums=$1
committed=$(tr -d '\r\n' < "$2")

if [ -z "${SIRENSONG_UPDATE_SIGNING_KEY:-}" ]; then
  echo "::error::SIRENSONG_UPDATE_SIGNING_KEY is not set" >&2
  exit 1
fi
if ! [[ $committed =~ ^[0-9a-f]{64}$ ]] || [[ $committed =~ ^0+$ ]]; then
  echo "::error::$2 holds no release key yet (a placeholder or not 64 hex digits)" >&2
  exit 1
fi

# Every listed file is the one being published.
(cd "$(dirname "$checksums")" && sha256sum --check --strict "$(basename "$checksums")")

work=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/sign.XXXXXX")
trap 'rm -rf "$work"' EXIT
umask 077
printf '%s\n' "$SIRENSONG_UPDATE_SIGNING_KEY" > "$work/key.pem"

# An Ed25519 public key in DER is a fixed 12-byte header and the 32 key bytes.
derived=$(openssl pkey -in "$work/key.pem" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n')
if [ "$derived" != "$committed" ]; then
  echo "::error::the signing key's public half is not the one in $2" >&2
  exit 1
fi

openssl pkeyutl -sign -rawin -inkey "$work/key.pem" -in "$checksums" -out "$checksums.sig"
rm "$work/key.pem"

# Check what was signed with the committed key alone, as an app would.
printf '302a300506032b6570032100%s' "$committed" | xxd -r -p > "$work/public.der"
size=$(wc -c < "$checksums.sig")
if [ "$size" -ne 64 ]; then
  echo "::error::expected a 64-byte signature, not $size bytes" >&2
  exit 1
fi
openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$work/public.der" \
  -in "$checksums" -sigfile "$checksums.sig"
