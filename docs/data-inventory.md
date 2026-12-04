# Data inventory

Record of the personal data Diceri processes (LGPD Art. 37, GDPR Art. 30). Every
table or store with personal data must be listed here in the same commit that adds it
(AGENTS.md §14, rule 26).

## Durable (SQLite)

| Table.field | Personal data | Purpose | Legal basis | Retention | Deletion path |
| --- | --- | --- | --- | --- | --- |
| `accounts.id` | pseudonymous id (reveals sign-up time) | primary key | contract (providing the account) | while the account exists | account erasure (planned: delete endpoint) |
| `accounts.username` | public handle, also the room's address (`/@name`) | identify the person and their room | contract | while the account exists | account erasure |
| `accounts.password_hash` | Argon2id hash of the password | sign the owner in | contract | while the account exists | account erasure |
| `accounts.mascot` | chosen symbol (not personal on its own) | show the room | contract | while the account exists | account erasure |
| `accounts.plan` | which plan the account is on (free, pro, team) | apply its call limits | contract | while the account exists | account erasure |
| `call_minutes` (account id, UTC day, minutes) | how many minutes of calls an account's rooms had each day; no call content | enforce plan limits and fair use of the free capacity | contract (plan limits), legitimate interest (fair use) | while the account exists | account erasure (cascade) |
| `signup_networks` (keyed hash of the sign-up network, account id, time) | an HMAC-SHA256, under a server secret, of the IPv4 address or IPv6 /64 an account was signed up from; never the raw address | a few room usernames per network (`DICERI_ACCOUNTS_PER_NETWORK`), so free capacity is not taken by mass sign-ups | legitimate interest (abuse prevention) | while the account exists | account erasure (cascade) |
| `voice_samples` (account id, encrypted recording, content type, time) | about 10 seconds of the person reading a sentence, encrypted with AES-256-GCM under `DICERI_VOICE_KEY` and bound to the account; biometric (voice) data | recreate the person's own voice for their translations, with the current or a future voice provider (ADR 0015) | consent, given through the terms of use when creating the account | while the account exists | "Delete my voice" (`DELETE /accounts/me/voice`) or account erasure (cascade); snapshots within 7 days |
| `account_voices` (account id, provider, provider voice id, time) | which voice clone at the voice provider (ElevenLabs or Inworld) belongs to the account; the clone itself is held by the provider | speak the person's translations in their own voice without re-cloning at every call (ADR 0017) | consent, given through the terms of use | while the recording is kept | "Delete my voice" (also deletes the clone at the provider) or account erasure (cascade) |
| `accounts.created_at` | sign-up time | operations, abuse handling | legitimate interest | while the account exists | account erasure |
| `sessions.*` | which account is signed in, SHA-256 of the session token, times | keep a browser signed in | contract | 30 days, or until sign-out | sign-out, expiry purge, cascade on account erasure |

Backups (`VACUUM INTO` snapshots) keep the 7 most recent days; erased rows disappear
from backups within that window.

## In memory only (lost on restart)

| Store | Personal data | Purpose | Retention |
| --- | --- | --- | --- |
| rooms | owner username, participants' display names and output languages, host/guest keys | run the meeting | until the room ends or the API restarts |
| rate limiter | client IP address | stop scripted abuse | about 10 minutes of inactivity |
| guests (ADR 0019) | guest id, guest key, the guest's voice recording and provider clone id | let a visitor join and speak in their own voice without an account | until they sign up (the recording moves to the account), decline ("no thanks"), the visit runs out (six hours, longer during a call), or the API restarts (guest clones are deleted when it starts again); the clone is deleted at the provider then |

## Never stored server-side

Passwords in plain text, audio, transcripts, translations and voice embeddings
([ADR 0006](decisions/0006-voice-cloning-consent.md),
[ADR 0007](decisions/0007-transcripts-stay-in-the-browser.md)). Voice clones live at the
speech provider only for the call and are deleted when the speaker leaves.

A call recording is made by the browser from its own tab, after the browser asks to share it,
and saved as a video file on that person's device; nothing of it reaches the server.
