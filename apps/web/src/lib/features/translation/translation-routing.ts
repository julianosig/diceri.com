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

/** What is known of a speaker when deciding whether their own voice is heard. */
export interface Speech {
	/** The language last detected in their speech, if any yet. */
	detected: string | undefined;
	/** The language they chose to hear, taken as the one they speak. */
	assumed: string | undefined;
}

/**
 * The original voice is heard only when its speaker speaks the listener's language;
 * anything else reaches the listener as the translation alone, never both, from the first
 * phrase. The language the speaker chose decides, not the one detected in their last phrase:
 * a short phrase is often taken for another language ("Entendí" for Portuguese), and the
 * original would then be heard over the whole next phrase. Without the translator in the
 * call there is no translation to wait for: the original is heard, or nothing would be.
 */
export function originalVolume(speech: Speech, listener: string, translating: boolean): number {
	const spoken = speech.assumed ?? speech.detected;
	return !translating || spoken === undefined || sameLanguage(spoken, listener) ? 1 : 0;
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
