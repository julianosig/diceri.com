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
  random 128-bit key in an `HttpOnly` cookie (`__Host-diceri_guest` over HTTPS, so no other
  subdomain can plant one). Guests live in the
  API's memory only, never on disk, like the rooms' host and request keys; a restart ends them
  (a guest in a call then has to join again).
- A visit lasts six hours, and at least three hours after the guest was last given call
  credentials, so it never ends during a call (plans cannot allow calls that long). An attempt
  that gets no credentials does not prolong it.
- At most 10,000 guests at once, and 20 per network (an office or school shares one address;
  told apart by the same keyed hash as sign-ups, or without `DICERI_NETWORK_KEY` by a key made
  up at startup, as guests' networks are never stored), so one network cannot take everyone's
  places or fill a room's voices; a visit records at most 5 voices and a network 30 an hour
  (each costs recognition and a clone), and guests' recordings take at most 512 MiB of memory
  in all (a refused upload is never charged; a visit is charged its largest kept recording);
  a person holds one join request per room (asking again replaces it), one network's guests
  wait with at most 3 in a room, and a visit that ends withdraws its requests.
- A guest may ask to join (knock) and record a voice, as an account does. Opening a room
  and everything under `/accounts` stay for accounts.
- A guest's recording and clone are kept like an account's (ADR 0015/0017) but in memory, so
  a reload reuses them. Their clones are named `diceri-guest-<deployment>-…` and all deleted
  when the API starts.
- A visit ends at once when its guest signs up, signs in to an account they had, declines
  ("no thanks"), or runs out of time. What it leaves is cleaned up in the background, never
  on the request, and retried each minute until done (counted against the caps meanwhile):
  its requests leave every open room (so no more call credentials) and so does its voice;
  after a sign-up its recording goes to the new account (stored encrypted, ADR 0015, unless the
  account already has one) and the account's clone is made from it at its next call; then the
  guest's clone and recording are deleted.
- Every ten minutes, and when the API starts, guest clones at the provider that no visit knows
  are deleted (left by a restart or a failed deletion).
- Without a voice key (development), recordings are not kept for anyone: a guest's clone lasts
  the call like everyone's, and the media agent's startup sweep removes any left behind.
- A room's voices are capped (32, above the 20 seats a room remembers plus its owner, so a
  voice that is not a seat's can always give way). When they are full, a voice gives its slot to the next
  person who needs one: first the oldest of someone who never asked to join, then of someone
  still waiting, then of someone let in who never came in (never the owner's, nor of anyone
  seated), so nobody keeps others from recording without being in the call.
- The owner's entry policy (host approval by default) remains what protects a room.

### Consequences

- Good, because a visitor is in the call in under a minute, and the sign-up offer comes
  after they have seen the product work.
- Good, because a guest who signs up keeps the voice they recorded: no second recording.
- Bad, because a guest's clone may live up to six hours instead of ending with the call
  (unless they decline at the end); it is never written to disk.
- Bad, because one person may claim a voice and a request in a room from several networks;
  the host's approval still decides who gets in.
- Bad, because an API restart ends guests' identities; their calls continue in the media
  server, but a reload has to start over.

### Confirmation

Unit tests for guests (start, authenticate, expiry), for recording and moving a guest's
voice; router tests for guests knocking and recording without an account, and for sign-up
moving the voice; end-to-end tests where guests join without signing up.
