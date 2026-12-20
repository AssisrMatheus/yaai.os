---
description: How device profiles keep grants, playback queues, recent searches and TV preferences separate across restarts.
tags: [specs, data, profiles]
---

# Profile store

Each profile repository has a single background owner. The YouTube and Twitch account workers each open a separate connection only for their own grants. The library worker owns viewer selection and other profile writes. The composition root supplies its absolute,
platform-private yaai.os data directory. See [[specs/device-store.spec]] and [[architecture/layers]].

## Rules

### Device storage

- Create the directory if absent. Open `device.sqlite3` with bundled SQLite, restrict file access to the owner on Unix and apply [[specs/device-store.spec#Connection and migrations]] on every open.
- The worker can also pass its existing private SQLite connection to the repository. Apply the same connection settings and migration checks before using it.
- Apply the embedded Diesel migration `20261212000000` once. It adds only the permanent `profile` table and leaves other device data intact. No credentials belong in this table.
- `profile.id` is a positive SQLite integer primary key allocated in creation order. Names may repeat. The basic list reads only IDs and names in ID order. The picker also reads preferences in the same query and exposes only the avatar and primary color. A corrupt preference object reports an error for that row's appearance without hiding other profiles.
- `profile.display_name` is required text. Create and rename trim whitespace and require 1 to 64 Unicode scalar values without control characters. SQLite also checks length and rejects empty or space-padded names.
- Each operation addresses a profile by ID. Missing and out-of-range IDs return a missing profile error. Storage and decoding failures are recoverable errors. Never replace an unreadable value with an empty one during a read.

### Queue

- `profile.queue_json` is nullable JSON object text. Null means no save yet and loads as an empty queue. Replace it in a single update after checking the active profile against the queue.
- Persist a whole [[specs/queue.spec#Profile and snapshot]] snapshot because the caller reads it as a unit. Include its profile ID, optional selected ID and ordered entries with occurrence ID, source ID, title ID, kind and availability. Revalidate profile and snapshot on load. Preserve unsigned occurrence and source IDs exactly.

### Queue labels

- Migration `20261212000002` adds nullable `profile.queue_labels_json`, a JSON array text sidecar that keeps display labels out of the opaque queue snapshot. Existing rows keep their snapshot and start with null, which reads as no labels.
- A labeled save validates the snapshot as above and requires exactly one label per snapshot entry ID. Trim each label and require 1 to 512 Unicode scalar values without control characters. Reject missing, extra or duplicate IDs. Write the snapshot and labels in one update, or neither.
- Store each label only as its occurrence ID and text, in queue order. Never store endpoints, credentials, artwork or other metadata.
- An ordinary queue save clears the sidecar in the same update, so labels never outlive the snapshot they describe.
- Read labels in queue order. Null reads as empty. SQLite rejects labels without a snapshot. Labels that do not match the stored snapshot's entry IDs in order are invalid data.

### Searches

- `profile.searches_json` is required JSON array text defaulting to `[]`. Keep the latest 20 distinct search strings per profile, newest first. Compare trimmed searches exactly. A repeated search moves to the front.
- Accept 1 to 256 Unicode scalar values after trimming, without control characters. Read and update the list in one immediate transaction. Clearing history changes only that profile's searches.

### Preferences

Optional `shelf_orders` maps home, library, videos and live to ordered lists of up to 64 distinct shelf keys (128 characters each). Missing orders use provider order. The existing overall preference size limit still applies.

- Migration `20261212000003` adds nullable `profile.preferences_json`, JSON object text of at most 4096 bytes. Existing rows start with null, which reads as the defaults below. A failed read never resets the value.
- `primary_color` stores one lowercase identifier per profile. Accept only `sea`, `sky`, `lilac`, `rose`, `amber`, `coral`, `orange`, `lime`, `mint`, `teal`, `blue`, `violet`, `pink` or `slate`. New profiles and older objects without the key use `sea`. A present but invalid value, including null, fails validation. The theme supplies the actual colors.
- `avatar` stores a stable integer emoji index from 0 through 23 in this order (🦊 🦉 🤖 🪐 🎬 🎧 🐱 🐻 🐺 🐼 🐧 🐰 👽 👻 🚀 🌙 🌞 ⭐ 🌵 🍄 🍃 ☕ 🍿 👑). Default to 0 for a new profile or an older object without the key. Reject null and unknown indices. Derive the avatar background from `primary_color`.
- One profile's preferences are a single value: `scale` (90, 100 or 110 percent, default 100), `columns` (4, 5 or 6, default 5), `sponsorblock`, `dearrow`, `reduced_motion` and `captions` (default off), `liquid_glass` (default on, also when absent in older objects) and `speed` (75, 100, 125, 150 or 175 percent, default 100).
- `subtitle_scale` accepts 80, 100 or 120 percent. `subtitle_language` stores two lowercase ASCII language letters or an empty string for the device language. `subtitle_style` stores `clear`, `outline` or `shaded`, `subtitle_color` stores `white` or `yellow` and `subtitle_position` stores `low` or `raised`, each as a lowercase string; any other value, including null or an object, fails validation. Missing keys in older objects select 100 percent, the device language, `clear`, `white` and `low`. The player supplies the actual colors and offsets.
- `categories` lists each home category key exactly once in display order: `resume`, `youtube`, `subscriptions`, `later`, `recent`, `music` and `watched` by default, all visible. On read only, upgrade a valid original six-category list by appending `watched` without changing any previous choices or writing the row. Reject missing categories on a new save. At least one stays visible. A custom `label` is trimmed to 1 to 32 Unicode scalar values without control characters; none means the app's default name. TV Home reads only the visibility of `resume`, `recent`, `youtube` and `later` per [[screens/tv-home.screen#Preferences]]. It keeps the other keys, the order and any label on a built-in category unchanged and unused.
- Allow up to eight additional library shortcuts among those categories. Each requires a name under the same label rules and a unique key made of `plex:` or `jellyfin:` followed by 64 lowercase hexadecimal digits. Keep at least one built-in category visible for the For you feed. Store no provider credentials, URLs or raw library identifiers here.
- Save validates the whole value and replaces it in one update, or writes nothing. Reads check the length before parsing, reject unknown fields and revalidate every rule. Invalid stored data is an error, never a silent default; only an explicit save replaces it.

### Provider grants

- Migration `20261212000001` adds three strict tables. Each has a required integer `profile_id` referencing `profile.id` with cascading deletion. Leave device-wide authorization untouched. Never infer its owner or use it as a fallback.
- `profile_plex` uses `profile_id` as its primary key. Store the account token in `credential` and an optional selected `machine_id`. Save before server choice if necessary. Rediscover connections and server tokens through [[specs/plex-source.spec]].
- `profile_jellyfin` uses `profile_id` as its primary key. Save the durable session token in `credential`, the configured `server` base URL including any path prefix and the selected `user_id`. Reject a missing HTTP(S) authority, user information, backslashes, queries and fragments. The adapter validates the URL before use per [[specs/jellyfin-source.spec]]. The composition root supplies the stable device identity.
- `profile_youtube` uses the composite primary key `(profile_id, client_id)`. Keep only the refresh token in `credential` for that OAuth client. Never persist temporary access tokens, user passwords or pairing codes. Device-level YouTube OAuth client registrations (`client_id`, `client_secret`) may be persisted in the dedicated `youtube_client` table in the owner-only local SQLite database; never commit them to version control (`BP-SEC-001`) or expose them in logs.
- Migration `20261219000001` adds nullable `profile_youtube.page_id` for the YouTube identity chosen for this profile and OAuth client. Null means no choice yet, including existing grants. Store the literal `owner` for an explicit account owner and 1 to 32 ASCII digits for a brand channel, preserving leading zeros. The worker passes an empty string for the explicit owner. Validate on read and write. A missing grant cannot supply or save a choice. Refresh token rotation preserves the choice. Removing the grant removes it.
- Migration `20261212000004` adds a separate strict `profile_twitch` table. Key by required integer `profile_id` referencing `profile.id` with cascading deletion and required `client_id` as a composite primary key. Store only the rotating refresh token in `credential`. Leave existing grants untouched and every profile initially disconnected from Twitch. The account worker saves the replacement before using the session, as in [[specs/twitch.spec#Device authorization]].
- All non-key data and the OAuth client ID are text. Require nonempty values when present. Reject surrounding whitespace and control characters on save and restore. Keep credentials and grant details out of diagnostics.
- Atomically replace one grant on sign-in or rotation. Load by exact key, returning absence only for a missing grant on an existing profile. Remove that key idempotently on sign-out or definitive revocation. Retain it on transient errors. Storage failures follow [[specs/device-store.spec#Connection and migrations]].

### YouTube OAuth clients

- Migration `20261219000000` adds the strict device-wide `youtube_client` table with primary key `kind` (`'tv'` for cached YouTube TV web app credentials, `'custom'` for user-supplied Google Cloud fallback credentials), non-empty trimmed `client_id` and `client_secret`, and optional non-empty trimmed `script_url` (present for `'tv'` cache entries to avoid redownloading unchanged scripts, absent for `'custom'`).
- Owner decision 2026-12-19: persisting OAuth client credentials in the local owner-only SQLite database is permitted; the prohibition on persisting secrets applies to version control (Git/GitHub, `BP-SEC-001`), logs and public builds.
- Upsert atomically by `kind` on discovery or phone submission (`ON CONFLICT(kind) DO UPDATE`). Load by exact `kind`, returning `Ok(None)` when absent. Remove by `kind` idempotently when invalidated or cleared. Keep `client_secret` redacted in `Debug` and error messages.

## Covers

- `packages/profile-store/`
- `apps/tv/src/main/kotlin/os/yaai/tv/ProfileAvatar.kt`
