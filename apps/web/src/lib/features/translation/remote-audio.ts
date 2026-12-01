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
		track.setVolume(this.#originalVolumeOf(participant));
	}

	/** Stops playing everything: the call was left. */
	clear(): void {
		for (const element of this.#elements.values()) element.remove();
		this.#elements.clear();
	}

	/** Silent unless this person speaks the language this listener hears (then no translation). */
	#originalVolumeOf(speaker: RemoteParticipant): number {
		return originalVolume(
			this.options.detectedLanguage(speaker.identity),
			speaker.attributes[OUTPUT_LANGUAGE_ATTRIBUTE],
			this.options.listener().outputLanguage
		);
	}

	#wants(publication: RemoteTrackPublication): boolean {
		const translated = parseTranslatedTrack(publication.trackName);
		return translated !== undefined && wantsTranslatedTrack(translated, this.options.listener());
	}

	#attach(track: RemoteAudioTrack, volume: number): void {
		track.setVolume(volume);
		const element = track.attach();
		element.hidden = true;
		document.body.append(element);
		this.#elements.set(track, element);
	}
}
