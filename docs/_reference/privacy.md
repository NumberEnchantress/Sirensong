---
title: Privacy
description: What Sirensong stores on your computer, what it sends and to whom, and what it never collects.
nav_order: 4
---

Sirensong is a desktop app that runs entirely on your computer. It has no
account of its own, no server, no telemetry, no analytics, and no advertising.
Its author receives nothing about you or how you use it.

This page covers the Sirensong app, version 0.8.0 and later. Earlier versions
kept sign-ins in files instead of the system credential store; update to a
current release.

## What stays on your computer

- **Spotify sign-ins.** The grants Spotify issues when you sign in, and the
  reusable playback credential, are kept in the system credential store:
  Credential Manager on Windows, Keychain on macOS, and Secret Service on
  Linux. The Flatpak, which cannot read your other passwords, seals them in
  its own folder with a key the Secret portal keeps for it. On Windows a copy encrypted for your Windows account also stays in
  the data folder, for when Credential Manager loses it. Your Spotify
  password never passes through Sirensong; you sign in on Spotify's own
  pages. A proxy password, if you set one, uses the same store.
- **Settings and history.** Settings, window positions, recent plays, the
  last session, skins, themes and MilkDrop presets live in the config
  directory. A copy started from the Windows ZIP keeps them, its state and
  its caches in `sirensong-data` next to it, so anyone who can read that
  folder, on a shared USB drive say, can read them.
- **Search log.** Off by default. With **Keep a search log** on, the results
  each search showed are kept in `search-log.json` in the state directory,
  every search until you clear them, and never leave this computer.
- **Caches.** Downloaded audio, artwork, lyrics and library metadata live in
  the cache directory and can be deleted at any time.
- **Local files.** Sirensong reads only the folders you add for local files,
  and copies the songs you add one at a time into its own state folder.
  Nothing about them is sent anywhere, except a song's artist, title, album
  and length to LRCLIB when the file has no lyrics of its own.
- **Spotify's app.** **Import from Spotify** in Settings → Sound reads
  the equalizer presets saved in Spotify's desktop app on this computer,
  from that app's own storage, and only when you choose it. Only the
  presets are kept; nothing there is sent anywhere or written to.
- **Request counts.** `request-counts.jsonl` in the state directory says how
  many requests of each kind Sirensong sent Spotify each quarter of an hour,
  under which of its two app IDs, whether music played here, whether music
  played on another device (yes or no, never which device or what), and what
  Spotify refused and for how long. It names kinds of request, with every ID left
  out, and nothing that was played, searched or opened. It is kept for 60 days
  and never leaves this computer. What librespot sends by itself, such as for
  audio, can't be counted.
- **Log.** `sirensong.log` records errors and diagnostics. It stays on your
  computer and never contains credentials; share it only if you choose to
  attach it to a bug report.

[Settings & Files](/settings-and-files/) lists every location and what is safe
to delete. **Sign out** in Settings removes the stored credentials and the
cached library metadata: playlists, Home and Liked Songs.

## What is sent, and to whom

Sirensong connects only to the services below.

- **Spotify.** Sign-in, your library, search, playlists, playback and Spotify
  Connect all go to Spotify, under your account. Spotify's own
  [privacy policy](https://www.spotify.com/legal/privacy-policy/) applies to
  that data. Home's **Made for you** and **Your top mixes** requests send an
  already verified Web API access token to Spotify's Home service as well as
  the playback session's Login5 bearer and client token. The resulting cards
  are cached in memory for ten minutes and saved in the account-scoped Home
  cache for the next start. Both caches are cleared on sign-out. If the Made
  for you request fails, the Web API receives playlist-name searches
  for approximate suggestions. Home's **New releases** request sends the
  playback session's Login5 bearer and client token to Spotify's Pathfinder
  service, which answers with the account's feed of new releases; when it
  cannot, the Web API is asked for the followed artists and their latest
  albums. The shelf is saved in the same Home cache.
- **LRCLIB.** When lyrics are open, in the panel or full screen, or the
  guessing game is playing, which times a song by its lyrics, and neither
  Spotify nor, for a local file, the file itself has lyrics for the song,
  Sirensong sends its artist, title, album and length to
  [lrclib.net](https://lrclib.net).
  Nothing identifying you is included. **Lyrics from LRCLIB** in
  Settings → Appearance, on by default, stops every request to it when off.
  Short overloads are retried within a
  20-second lookup budget, respecting `Retry-After`; search can recover when
  the exact lookup is temporarily unavailable. A failed lookup can use older
  cached lyrics, but never caches an outage as a missing transcription.
- **GitHub.** The first opening of MilkDrop fetches its preset packs from
  GitHub. No Spotify data is sent. Sirensong does not check GitHub for
  updates.
- **Your local network.** Sirensong looks for Spotify Connect speakers over
  mDNS and talks to the ones you choose.

Covers and avatars are fetched over HTTPS from Spotify's image hosts only
(`scdn.co` and `spotifycdn.com`); a picture anywhere else shows a placeholder.
Sirensong's own connections go only to the hosts listed in `src/egress.rs`,
whatever an answer or a redirect says.

Links you open from the app, such as the Winamp Skin Museum or this website,
open in your browser.

## This website

spotifast.rocks counts page visits with [Plausible](https://plausible.io/data-policy),
which uses no cookies and collects no personal data. The app itself contains
no analytics.

## Questions

Ask on [GitHub](https://github.com/crmne/spotifast/issues).

## Optional Spotify Soloist

Enabling [Soloist](/soloist/) downloads Spotify's separate software from
`soloist-builds.spotifycdn.com`. It makes its own Spotify connections under
Spotify's privacy policy, including any diagnostics its binary implements.
Sirensong's proxy does not configure those streaming connections. The personal
key is saved in the system credential store, but Soloist requires it in the
running process's arguments. Sirensong does not log those arguments or the
child's output. Pairing state is stored in Sirensong's private state folder
and removed at sign-out. Its unauthenticated local control socket is bound
to loopback only, never to the LAN. See the setup page for details and limits.
