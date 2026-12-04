import { describe, expect, it } from 'vitest';
import { formatElapsed, pickRecordingFormat, recordingFileName } from './recording-format.ts';

describe('pickRecordingFormat', () => {
	it('prefers MP4, which plays everywhere', () => {
		expect(pickRecordingFormat(() => true)).toEqual({
			mimeType: 'video/mp4;codecs=avc1,mp4a.40.2',
			extension: 'mp4'
		});
	});

	it('falls back to WebM where the browser records no MP4', () => {
		const format = pickRecordingFormat((type) => type.startsWith('video/webm'));
		expect(format).toEqual({ mimeType: 'video/webm;codecs=vp9,opus', extension: 'webm' });
	});

	it('finds nothing in a browser that records no video', () => {
		expect(pickRecordingFormat(() => false)).toBeUndefined();
	});
});

describe('recordingFileName', () => {
	it('names the file after when the recording started', () => {
		expect(recordingFileName(new Date(2026, 11, 4, 9, 5).getTime(), 'mp4')).toBe(
			'diceri-2026-12-04-09-05.mp4'
		);
	});
});

describe('formatElapsed', () => {
	it('shows minutes and seconds, and hours once there are any', () => {
		expect(formatElapsed(0)).toBe('0:00');
		expect(formatElapsed(65.7)).toBe('1:05');
		expect(formatElapsed(3600 + 2 * 60 + 3)).toBe('1:02:03');
	});
});
