---
status: accepted
date: 2026-12-01
---

# Guests join without an account and sign up after the call

Supersedes [ADR 0013](0013-accounts-to-join-and-per-network-limit.md) for people joining
someone else's room (hosts still sign in, and the per-network sign-up cap stays). Keeps
[ADR 0014](0014-own-voice-required-to-join.md): guests record their own voice too.

## Context and problem statement

Someone who receives a link wants to talk now. Signing up before the call loses many of
them, and nothing in the call needs a guest's account: every minute is charged to the room's
owner (`admit_owner_of`), the owner approves who comes in, and seats and voices only need a
stable id for the visit. Signing up at the end of a call that went well converts better.

## Considered options

- Keep requiring an account to join (ADR 0013).
- Anonymous guests with no voice (captions only), sign-up at the end.
- Guests with a short-lived identity that records its own voice; at the end the guest may
  sign up and keep that voice, or it is deleted.

## Decision outcome

Chosen option: "guests with a short-lived identity", because joining takes only a name, the
language to hear (from the browser's languages, changeable), the microphone and camera, and
the recording, and nothing of the product (own voice, host approval, owner's plan) is lost.

- `POST /api/v1/guests` starts a guest: an id (a UUIDv7 `AccountId`, never an account) and a
  random 128-bit key in an `HttpOnly` cookie (`diceri_guest`, `Path=/api`). Only the key's
  SHA-256 is kept. Guests live in the API's memory, never on disk, for at most
  `GUEST_TTL` (6 hours); a restart ends them (a guest in a call then has to join again).
- A guest may ask to join (knock) and record a voice, as an account does. Reusing a kept
  voice, opening a room and everything under `/accounts` stay for accounts.
- A guest's recording and clone are kept like an account's (ADR 0015/0017) but in memory:
  the clone is reused across reloads and calls of the visit.
- Signing up with a guest cookie moves the guest's voice to the new account: the recording
  is stored encrypted (ADR 0015) and the clone becomes the account's (ADR 0017). The guest
  then ends.
- A guest who declines (the end screen's "no thanks"), and every guest at the end of its
  lifetime, is forgotten: the clone is deleted at the provider and the recording dropped.
- The owner's entry policy (host approval by default) remains what protects a room; the
  per-address write limit bounds how fast guests can be started, and at most
  `MAX_GUESTS` (1,000) exist at once.

### Consequences

- Good, because a visitor is in the call in under a minute, and the sign-up offer comes
  after they have seen the product work.
- Good, because a guest who signs up keeps the voice they recorded: no second recording.
- Bad, because a guest's clone may live up to six hours instead of ending with the call
  (unless they decline at the end); it is never written to disk.
- Bad, because an API restart ends guests' identities; their calls continue in the media
  server, but a reload has to start over.

### Confirmation

Unit tests for guests (start, authenticate, expiry), for recording and moving a guest's
voice; router tests for guests knocking and recording without an account, and for sign-up
moving the voice; end-to-end tests where guests join without signing up.
