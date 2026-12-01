import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { ApiError } from '#lib/api/http-client.ts';
import { currentAccount } from '#lib/features/account/index.ts';
import { getUserProfile, getUserRoom } from '#lib/features/room/index.ts';
import type { PageLoad } from './$types';

/**
 * `/@username` is for joining someone's room. Its owner is sent to `/open` (hosting
 * lives there); a signed-out visitor to a live room joins as a guest (ADR 0019) and is
 * offered an account after the call. Otherwise: the live room, or — while there is none —
 * who the address belongs to (if anyone).
 */
export const load: PageLoad = async ({ params, fetch }) => {
	const username = params.username.toLowerCase();
	// `undefined`: could not tell (never taken for signed out, so never made a guest).
	const account = await currentAccount(fetch).catch(() => undefined);
	if (account?.username === username) redirect(307, resolve('/open'));
	try {
		const room = await getUserRoom(username, fetch);
		// A room is live for visitors once someone is in its call (`people` unknown: live).
		// Signed out, or could not tell: a guest visit lets them in either way (an account, if
		// there is one, still comes first at the API), started by the page itself (never by a
		// link's preload). Only a known guest is offered an account.
		const visitor = room.people !== 0 && !account;
		return { username, room, profile: null, visitor, guest: visitor && account === null };
	} catch (cause) {
		if (!(cause instanceof ApiError && cause.status === 404)) throw cause;
		const profile = await getUserProfile(username, fetch);
		return { username, room: null, profile, visitor: false, guest: false };
	}
};
