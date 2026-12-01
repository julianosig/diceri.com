/**
 * Lets this browser's tabs tell each other which call they are in, so a second tab opened on
 * the same room can say so before joining: a person has one seat, and joining from another
 * tab moves the call there. Without `BroadcastChannel` nothing is announced or known.
 */
const CHANNEL = 'diceri:calls';

interface Message {
	kind: 'ask' | 'here';
	room: string;
}

function open(): BroadcastChannel | undefined {
	try {
		return new BroadcastChannel(CHANNEL);
	} catch {
		return undefined;
	}
}

/** While this tab is in `room`'s call, answers tabs that ask; returns how to stop. */
export function announceInCall(room: string): () => void {
	const channel = open();
	if (!channel) return () => undefined;
	channel.onmessage = (event: MessageEvent<Message>) => {
		if (event.data.kind === 'ask' && event.data.room === room) {
			channel.postMessage({ kind: 'here', room } satisfies Message);
		}
	};
	return () => {
		channel.close();
	};
}

/** Whether another tab of this browser is in `room`'s call (it answers within a moment). */
export function inCallElsewhere(room: string, waitMs = 400): Promise<boolean> {
	const channel = open();
	if (!channel) return Promise.resolve(false);
	return new Promise((resolve) => {
		const answer = (elsewhere: boolean): void => {
			clearTimeout(timer);
			channel.close();
			resolve(elsewhere);
		};
		const timer = setTimeout(() => {
			answer(false);
		}, waitMs);
		channel.onmessage = (event: MessageEvent<Message>) => {
			if (event.data.kind === 'here' && event.data.room === room) answer(true);
		};
		channel.postMessage({ kind: 'ask', room } satisfies Message);
	});
}
