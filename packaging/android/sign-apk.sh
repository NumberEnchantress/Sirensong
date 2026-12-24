#!/usr/bin/env bash
# Signs the phone app's release APK with Sirensong's Android key and checks it.
#
#     ANDROID_KEYSTORE_BASE64=<base64 PKCS#12> ANDROID_KEYSTORE_PASSWORD=<password> \
#     ANDROID_BUILD_TOOLS=<build-tools folder> \
#       bash packaging/android/sign-apk.sh UNSIGNED SIGNED CERTIFICATE_SHA256
#
# The keystore holds one key, whose password is the store's. It is written
# to a private temporary folder only while apksigner runs, and removed
# whatever happens. CERTIFICATE_SHA256 (packaging/android/release-certificate.sha256)
# names the certificate every Sirensong APK carries: Android installs an
# update only over an app signed with the same one. Refuses a placeholder,
# any other certificate, Android's debug certificate, and an APK whose
# native libraries are not aligned for 16 KB pages.
set -euo pipefail

unsigned=$1
signed=$2
committed=$(tr -d '\r\n' < "$3" | tr 'A-F' 'a-f')
tools=${ANDROID_BUILD_TOOLS:?ANDROID_BUILD_TOOLS is not set}
apksigner=$tools/apksigner
[ -e "$apksigner" ] || apksigner=$tools/apksigner.bat
zipalign=$tools/zipalign
[ -e "$zipalign" ] || zipalign=$tools/zipalign.exe

for name in ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD; do
  if [ -z "${!name:-}" ]; then
    echo "::error::$name is not set" >&2
    exit 1
  fi
done
if ! [[ $committed =~ ^[0-9a-f]{64}$ ]] || [[ $committed =~ ^0+$ ]]; then
  echo "::error::$3 names no release certificate yet (a placeholder or not 64 hex digits)" >&2
  exit 1
fi

# Native libraries stored uncompressed on 16 KB pages, as phones with
# 16 KB pages need, before and after signing.
"$zipalign" -c -P 16 4 "$unsigned"

work=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/apk.XXXXXX")
trap 'rm -rf "$work"' EXIT
umask 077
printf '%s' "$ANDROID_KEYSTORE_BASE64" | tr -d ' \r\n' | base64 -d > "$work/release.p12"
"$apksigner" sign --ks "$work/release.p12" --ks-type PKCS12 --ks-key-alias sirensong \
  --ks-pass env:ANDROID_KEYSTORE_PASSWORD --key-pass env:ANDROID_KEYSTORE_PASSWORD \
  --out "$work/signed.apk" "$unsigned"
rm -f "$work/release.p12"

"$apksigner" verify --verbose --print-certs "$work/signed.apk" | tr -d '\r' > "$work/verify.txt"
grep -qx 'Number of signers: 1' "$work/verify.txt" || {
  echo "::error::the APK must carry exactly one signer" >&2
  exit 1
}
grep -Eq '^Verified using v[23] scheme .*: true$' "$work/verify.txt" || {
  echo "::error::the APK is not signed with APK Signature Scheme v2 or v3" >&2
  exit 1
}
if grep -q '^Signer #1 certificate DN: .*CN=Android Debug' "$work/verify.txt"; then
  echo "::error::the APK is signed with an Android debug certificate" >&2
  exit 1
fi
actual=$(sed -nE 's/^Signer #1 certificate SHA-256 digest: ([0-9a-f]{64})$/\1/p' "$work/verify.txt")
if [ "$actual" != "$committed" ]; then
  echo "::error::the APK's certificate is ${actual:-unknown}, but $3 names $committed" >&2
  exit 1
fi
"$zipalign" -c -P 16 4 "$work/signed.apk"
mv "$work/signed.apk" "$signed"
echo "Signed $signed with certificate $actual"
