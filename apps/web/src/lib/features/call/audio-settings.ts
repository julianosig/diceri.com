import type { AudioCaptureOptions, LocalAudioTrack } from 'livekit-client';

/** What can be changed on a microphone already open (everything but the device). */
export type CaptureConstraints = Pick<
	AudioCaptureOptions,
	'echoCancellation' | 'noiseSuppression' | 'autoGainControl' | 'voiceIsolation'
>;

/**
 * Enhanced (ML) noise filtering, applied on top of browser processing:
 * - `off`: browser processing only.
 * - `noise`: Krisp noise cancellation; removes non-speech background noise.
 * - `voice`: Krisp background voice cancellation; keeps only the main speaker.
 *   Billed separately by LiveKit Cloud.
 */
export type EnhancedFilter = 'off' | 'noise' | 'voice';

/**
 * What a person can change about their microphone. Echo cancellation is not among them: it is
 * always on, or everyone else would hear their own voice (and its translation) come back.
 */
export interface AudioSettings {
	deviceId: string | undefined;
	noiseSuppression: boolean;
	autoGainControl: boolean;
	voiceIsolation: boolean;
	enhancedFilter: EnhancedFilter;
}

export const DEFAULT_AUDIO_SETTINGS: AudioSettings = {
	deviceId: undefined,
	noiseSuppression: true,
	autoGainControl: true,
	voiceIsolation: false,
	enhancedFilter: 'noise'
};

/**
 * Browser capture constraints. Krisp models are trained on raw audio, so the
 * browser's own noise suppression is disabled while an enhanced filter is on.
 */
export function toCaptureOptions(settings: AudioSettings): AudioCaptureOptions {
	const enhanced = settings.enhancedFilter !== 'off';
	return {
		deviceId: settings.deviceId,
		echoCancellation: true,
		noiseSuppression: enhanced ? false : settings.noiseSuppression,
		autoGainControl: settings.autoGainControl,
		voiceIsolation: enhanced ? false : settings.voiceIsolation
	};
}

/** The settings a change touches. */
export function settingKeys(patch: Partial<AudioSettings>): (keyof AudioSettings)[] {
	return Object.keys(patch) as (keyof AudioSettings)[];
}

/** The values `from` has for `keys`. */
export function valuesOf(
	from: AudioSettings,
	keys: (keyof AudioSettings)[]
): Partial<AudioSettings> {
	return Object.fromEntries(keys.map((key) => [key, from[key]]));
}

/** The capture settings without the device, for a microphone already open. */
export function captureConstraints(settings: AudioSettings): CaptureConstraints {
	const options = toCaptureOptions(settings);
	return {
		echoCancellation: options.echoCancellation,
		noiseSuppression: options.noiseSuppression,
		autoGainControl: options.autoGainControl,
		voiceIsolation: options.voiceIsolation
	};
}

/** The settings in `now` that differ from `before`. */
export function changedSince(before: AudioSettings, now: AudioSettings): Partial<AudioSettings> {
	const keys = (Object.keys(now) as (keyof AudioSettings)[]).filter(
		(key) => now[key] !== before[key]
	);
	return valuesOf(now, keys);
}

/** Reopens the microphone with `settings`; LiveKit opens the default device with no other
 * constraints, so they are applied to it after it opens. */
export async function restartWith(track: LocalAudioTrack, settings: AudioSettings): Promise<void> {
	await track.restartTrack(toCaptureOptions(settings));
	if (!settings.deviceId) await track.applyConstraints(captureConstraints(settings));
}
