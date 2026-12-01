/**
 * Contract with the media agent (apps/media-agent/src/track_names.rs) and the
 * rules deciding what each listener hears.
 */

export const AGENT_IDENTITY = 'diceri-translator';
export const CAPTIONS_TOPIC = 'diceri.captions';
/** Attribute with the language a participant hears everyone in (set by the API token). */
export const OUTPUT_LANGUAGE_ATTRIBUTE = 'output_language';

export interface TranslatedTrack {
	speaker: string;
	language: string;
}

/** Parses `tr:<speaker identity>:<language>`; anything else is not a translation. */
export function parseTranslatedTrack(name: string): TranslatedTrack | undefined {
	const match = /^tr:(.+):([A-Za-z]{2,3}(?:-[A-Z]{2})?)$/.exec(name);
	if (!match?.[1] || !match[2]) return undefined;
	return { speaker: match[1], language: match[2] };
}

/** Same base language (`pt-BR` and `pt` match): no translation needed. */
export function sameLanguage(a: string | undefined, b: string | undefined): boolean {
	if (!a || !b) return false;
	return a.split('-')[0]?.toLowerCase() === b.split('-')[0]?.toLowerCase();
}

/**
 * The original voice is heard only while its speaker speaks the listener's language;
 * anything else reaches the listener as the translation alone, never both. Until speech is
 * detected, the speaker is taken to speak the language they chose to hear (`assumed`), so
 * even the first phrase of another language is silent.
 */
export function originalVolume(
	detectedLanguage: string | undefined,
	assumed: string | undefined,
	listener: string
): number {
	const spoken = detectedLanguage ?? assumed;
	return spoken === undefined || sameLanguage(spoken, listener) ? 1 : 0;
}

export interface Listener {
	identity: string;
	/** Language this listener hears everyone in. */
	outputLanguage: string;
}

/** Whether a listener plays a translated track: others translated into their language. */
export function wantsTranslatedTrack(track: TranslatedTrack, listener: Listener): boolean {
	return (
		track.speaker !== listener.identity && sameLanguage(track.language, listener.outputLanguage)
	);
}
