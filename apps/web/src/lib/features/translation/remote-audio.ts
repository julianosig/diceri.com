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
			if (this.#wants(publication)) this.#attach(track, 1);
			else publication.setSubscribed(false);
			return;
		}
		this.#attach(track, this.#originalVolumeOf(participant));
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

	/** Re-applies what is heard of `speaker`'s own voice (their language was just detected). */
	updateOriginal(speaker: string): void {
		const participant = this.options.room.remoteParticipants.get(speaker);
		const track = participant?.getTrackPublication(Track.Source.Microphone)?.track;
		if (!participant || !(track instanceof RemoteAudioTrack)) return;
		this.#setVolume(track, this.#originalVolumeOf(participant));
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
	#originalVolumeOf(speaker: RemoteParticipant): number {
		const speech = {
			detected: this.options.detectedLanguage(speaker.identity),
			assumed: speaker.attributes[OUTPUT_LANGUAGE_ATTRIBUTE]
		};
		const translating = this.options.room.remoteParticipants.has(AGENT_IDENTITY);
		return originalVolume(speech, this.options.listener().outputLanguage, translating);
	}

	#wants(publication: RemoteTrackPublication): boolean {
		const translated = parseTranslatedTrack(publication.trackName);
		return translated !== undefined && wantsTranslatedTrack(translated, this.options.listener());
	}

	#attach(track: RemoteAudioTrack, volume: number): void {
		const element = track.attach();
		element.hidden = true;
		document.body.append(element);
		this.#elements.set(track, element);
		this.#setVolume(track, volume);
	}

	/** Also mutes the element: Safari on iPhone and iPad ignores a volume of 0. */
	#setVolume(track: RemoteAudioTrack, volume: number): void {
		track.setVolume(volume);
		const element = this.#elements.get(track);
		if (element) element.muted = volume === 0;
	}
}
