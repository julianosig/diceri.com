import { requestVoid } from '#lib/api/http-client.ts';

/**
 * Starts (or keeps) a guest visit for joining someone's room without an account (ADR 0019).
 * Its key lives in an HttpOnly cookie the browser sends by itself.
 */
export function startGuestVisit(fetchFn?: typeof fetch): Promise<void> {
	return requestVoid('/guests', { method: 'POST', fetchFn });
}

/** "No thanks": ends the visit and deletes the voice recorded during it. */
export function endGuestVisit(fetchFn?: typeof fetch): Promise<void> {
	return requestVoid('/guests/me', { method: 'DELETE', fetchFn });
}
