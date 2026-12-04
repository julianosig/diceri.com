import {
	RemoteAudioTrack,
	Track,
	type RemoteParticipant,
	type RemoteTrack,
	type RemoteTrackPublication,
	type Room
} from 'livekit-client';
import {
	AGENT_IDENTITY,
	OUTPUT_LANGUAGE_ATTRIBUTE,
	originalVolume,
	parseTranslatedTrack,
	wantsTranslatedTrack,
	type Listener
} from './translation-routing.ts';

export interface RemoteAudioOptions {
	room: Room;
	/** Who is listening here, and in which language. */
	listener: () => Listener;
	/** The language last detected in a speaker's speech, if any yet. */
	detectedLanguage: (speaker: string) => string | undefined;
}

/**
 * What this listener hears of the others: the translation into their language, or the
 * original voice when it is already in that language (never both); translations into other
 * languages are unsubscribed.
 */
export class RemoteAudio {
	// Bookkeeping only, never rendered, so it does not need to be reactive.
	#elements = new Map<RemoteTrack, HTMLMediaElement>();

	constructor(private readonly options: RemoteAudioOptions) {}

	/** A track was subscribed: plays what this listener should hear of it. */
	subscribed(
		track: RemoteTrack,
		publication: RemoteTrackPublication,
		participant: RemoteParticipant
	): void {
		if (!(track instanceof RemoteAudioTrack)) return;
		if (participant.identity === AGENT_IDENTITY) {
			if (this.#wants(publication)) this.#play(track, true);
			else publication.setSubscribed(false);
			return;
		}
		this.#play(track, this.#originalHeard(participant));
	}

	/** A translation was published: left unsubscribed unless it is into this listener's language. */
	published(publication: RemoteTrackPublication): void {
		if (publication.trackName.startsWith('tr:') && !this.#wants(publication)) {
			publication.setSubscribed(false);
		}
	}

	unsubscribed(track: RemoteTrack): void {
		this.#elements.get(track)?.remove();
		this.#elements.delete(track);
	}

	/** Re-applies whether `speaker`'s own voice is heard. */
	updateOriginal(speaker: string): void {
		const participant = this.options.room.remoteParticipants.get(speaker);
		const track = participant?.getTrackPublication(Track.Source.Microphone)?.track;
		if (!participant || !(track instanceof RemoteAudioTrack)) return;
		this.#play(track, this.#originalHeard(participant));
	}

	/** Stops playing everything: the call was left. */
	clear(): void {
		for (const element of this.#elements.values()) element.remove();
		this.#elements.clear();
	}

	/** The translator came or went: what is heard of everyone's own voice follows. */
	translatorChanged(participant: RemoteParticipant): void {
		if (participant.identity !== AGENT_IDENTITY) return;
		for (const speaker of this.options.room.remoteParticipants.keys()) {
			this.updateOriginal(speaker);
		}
	}

	/**
	 * Silent unless this person speaks the language this listener hears (then there is no
	 * translation), or nobody is translating (then nothing else would be heard).
	 */
	#originalHeard(speaker: RemoteParticipant): boolean {
		const speech = {
			detected: this.options.detectedLanguage(speaker.identity),
			assumed: speaker.attributes[OUTPUT_LANGUAGE_ATTRIBUTE]
		};
		const translating = this.options.room.remoteParticipants.has(AGENT_IDENTITY);
		return originalVolume(speech, this.options.listener().outputLanguage, translating) > 0;
	}

	#wants(publication: RemoteTrackPublication): boolean {
		const translated = parseTranslatedTrack(publication.trackName);
		return translated !== undefined && wantsTranslatedTrack(translated, this.options.listener());
	}

	/**
	 * Plays `track` or stops it. A silenced original is not attached at all, so nothing can
	 * play it: unlocking audio unmutes every attached element, and Safari on iPhone ignores
	 * a volume of 0.
	 */
	#play(track: RemoteAudioTrack, on: boolean): void {
		const element = this.#elements.get(track);
		if (!on) {
			if (!element) return;
			track.detach(element);
			element.remove();
			this.#elements.delete(track);
			return;
		}
		if (element) return;
		const attached = track.attach();
		attached.hidden = true;
		document.body.append(attached);
		this.#elements.set(track, attached);
	}
}
