/** A container and codecs the browser can record the call in. */
export interface RecordingFormat {
	mimeType: string;
	extension: 'mp4' | 'webm';
}

/** MP4 first, since it plays everywhere (phones, messengers, editors); WebM where MP4 is missing. */
const PREFERRED: readonly RecordingFormat[] = [
	{ mimeType: 'video/mp4;codecs=avc1,mp4a.40.2', extension: 'mp4' },
	{ mimeType: 'video/mp4', extension: 'mp4' },
	{ mimeType: 'video/webm;codecs=vp9,opus', extension: 'webm' },
	{ mimeType: 'video/webm;codecs=vp8,opus', extension: 'webm' },
	{ mimeType: 'video/webm', extension: 'webm' }
];

/** The first format the browser records, or `undefined` when it records none of them. */
export function pickRecordingFormat(
	isSupported: (mimeType: string) => boolean
): RecordingFormat | undefined {
	return PREFERRED.find((format) => isSupported(format.mimeType));
}

const pad = (value: number): string => String(value).padStart(2, '0');

/** `diceri-2026-12-04-15-30.mp4`: when the recording started, in the caller's local time. */
export function recordingFileName(startedAtMs: number, extension: string): string {
	const startedAt = new Date(startedAtMs);
	const day = `${String(startedAt.getFullYear())}-${pad(startedAt.getMonth() + 1)}-${pad(startedAt.getDate())}`;
	return `diceri-${day}-${pad(startedAt.getHours())}-${pad(startedAt.getMinutes())}.${extension}`;
}

/** How long it has been recording: `m:ss`, or `h:mm:ss` from an hour on. */
export function formatElapsed(seconds: number): string {
	const whole = Math.max(0, Math.floor(seconds));
	const hours = Math.floor(whole / 3600);
	const minutes = Math.floor(whole / 60) % 60;
	const rest = pad(whole % 60);
	return hours > 0 ? `${String(hours)}:${pad(minutes)}:${rest}` : `${String(minutes)}:${rest}`;
}
