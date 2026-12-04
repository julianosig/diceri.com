import {
	pickRecordingFormat,
	recordingFileName,
	type RecordingFormat
} from './recording-format.ts';

/** Enough for a sharp screen of tiles and captions, without filling memory on a long call. */
const VIDEO_BITS_PER_SECOND = 2_500_000;
const AUDIO_BITS_PER_SECOND = 128_000;
/** How often the recording is handed over in pieces, so stopping loses at most this much. */
const SLICE_MS = 1000;
/** How long a problem starting a recording stays on screen. */
const PROBLEM_MS = 8000;

/** Chrome's options to offer only this tab, with its sound (not all in TypeScript's types). */
interface TabCapture extends DisplayMediaStreamOptions {
	preferCurrentTab?: boolean;
	selfBrowserSurface?: 'include' | 'exclude';
	surfaceSwitching?: 'include' | 'exclude';
	systemAudio?: 'include' | 'exclude';
}

const THIS_TAB: TabCapture = {
	video: { frameRate: { max: 30 }, width: { max: 1920 }, height: { max: 1080 } },
	audio: true,
	preferCurrentTab: true,
	selfBrowserSurface: 'include',
	surfaceSwitching: 'exclude',
	systemAudio: 'exclude'
};

/** `noTabSound`: the tab's sound was not shared; `failed`: the browser could not record. */
export type RecordingProblem = 'noTabSound' | 'failed';

/** What a running recording holds on to until it is saved. */
interface Capture {
	recorder: MediaRecorder;
	screen: MediaStream;
	context: AudioContext;
	mix: MediaStreamAudioDestinationNode;
	timer: ReturnType<typeof setInterval>;
}

/**
 * Records the call exactly as this tab shows it, with what the caller hears (the
 * translations) and says (their microphone), into a video file saved on their device.
 * Nothing is uploaded: the browser asks to capture its own tab, and the file is downloaded
 * when the recording stops, also when the call ends.
 */
export class CallRecorder {
	recording = $state(false);
	/** Seconds recorded so far. */
	elapsed = $state(0);
	/** Why the last recording could not start. */
	problem = $state<RecordingProblem | undefined>();
	#problemTimer: ReturnType<typeof setTimeout> | undefined;
	#capture: Capture | undefined;
	#microphone: MediaStreamTrack | undefined;
	#microphoneNode: MediaStreamAudioSourceNode | undefined;
	/** Bumped by `stop`, so a capture the browser grants after it is dropped at once. */
	#attempt = 0;
	#starting = false;

	/** Desktop browsers that can capture a tab and record video. */
	static get supported(): boolean {
		return (
			typeof MediaRecorder !== 'undefined' &&
			'mediaDevices' in navigator &&
			typeof navigator.mediaDevices.getDisplayMedia === 'function' &&
			pickRecordingFormat((type) => MediaRecorder.isTypeSupported(type)) !== undefined
		);
	}

	/** The microphone the call sends now; it changes with the audio settings. */
	useMicrophone(track: MediaStreamTrack | undefined): void {
		if (track === this.#microphone) return;
		this.#microphone = track;
		if (this.#capture) this.#connectMicrophone(this.#capture);
	}

	async start(): Promise<void> {
		// One at a time: the last one may still be saving.
		if (this.recording || this.#starting || this.#capture) return;
		this.problem = undefined;
		const format = pickRecordingFormat((type) => MediaRecorder.isTypeSupported(type));
		if (!format) return;
		const attempt = this.#attempt;
		this.#starting = true;
		// Created on the click, so the browser lets it run.
		const context = new AudioContext();
		let screen: MediaStream;
		try {
			screen = await navigator.mediaDevices.getDisplayMedia(THIS_TAB);
		} catch {
			// Declined in the browser's prompt: nothing is recorded.
			void context.close().catch(() => undefined);
			return;
		} finally {
			this.#starting = false;
		}
		const drop = () => {
			for (const track of screen.getTracks()) track.stop();
			void context.close().catch(() => undefined);
		};
		// The call ended while the prompt was open.
		if (attempt !== this.#attempt) {
			drop();
			return;
		}
		// Without the tab's sound the file would hold none of the others' voices.
		const tabSound = screen.getAudioTracks().at(0);
		if (!tabSound) {
			drop();
			this.#flag('noTabSound');
			return;
		}
		try {
			this.#begin(format, screen, context, tabSound);
		} catch {
			// The browser could not record after all: nothing keeps capturing.
			// Whatever got going is let go of; closing twice is harmless.
			this.stop();
			drop();
			this.#flag('failed');
		}
	}

	/** Stops and saves the file; also what leaving the call does. */
	stop(): void {
		this.#attempt += 1;
		const capture = this.#capture;
		if (!capture) return;
		this.recording = false;
		clearInterval(capture.timer);
		window.removeEventListener('beforeunload', keepOpen);
		// Saved once the recorder hands over its last piece (`onstop`).
		if (capture.recorder.state === 'inactive') this.#release(capture);
		else capture.recorder.stop();
	}

	/** `tabSound`: everything this tab plays, the translations and anyone heard as they spoke. */
	#begin(
		format: RecordingFormat,
		screen: MediaStream,
		context: AudioContext,
		tabSound: MediaStreamTrack
	): void {
		const mix = context.createMediaStreamDestination();
		context.createMediaStreamSource(new MediaStream([tabSound])).connect(mix);
		const recorder = new MediaRecorder(
			new MediaStream([...screen.getVideoTracks(), ...mix.stream.getAudioTracks()]),
			{
				mimeType: format.mimeType,
				videoBitsPerSecond: VIDEO_BITS_PER_SECOND,
				audioBitsPerSecond: AUDIO_BITS_PER_SECOND
			}
		);
		// Started before anything is kept, so a browser refusing it leaves nothing behind
		// (the caller drops the capture); its first piece comes after this task.
		recorder.start(SLICE_MS);
		const startedAt = Date.now();
		const timer = setInterval(() => {
			this.elapsed = (Date.now() - startedAt) / 1000;
		}, 1000);
		const capture: Capture = { recorder, screen, context, mix, timer };
		const chunks: Blob[] = [];
		recorder.ondataavailable = (event) => {
			if (event.data.size > 0) chunks.push(event.data);
		};
		recorder.onstop = () => {
			if (chunks.length > 0) {
				const type = format.mimeType.split(';')[0] ?? format.mimeType;
				save(new Blob(chunks, { type }), recordingFileName(startedAt, format.extension));
			}
			this.#release(capture);
		};
		// Whatever was recorded is kept, even when the browser stops the recorder itself.
		recorder.onerror = () => {
			this.stop();
		};
		// "Stop sharing" in the browser's own bar ends the recording too.
		screen
			.getVideoTracks()
			.at(0)
			?.addEventListener('ended', () => {
				this.stop();
			});
		this.#capture = capture;
		this.#connectMicrophone(capture);
		this.elapsed = 0;
		this.recording = true;
		// Closing the tab would lose the recording: the browser asks first.
		window.addEventListener('beforeunload', keepOpen);
	}

	/** Shown for a moment, then gone: the call goes on. */
	#flag(problem: RecordingProblem): void {
		this.problem = problem;
		clearTimeout(this.#problemTimer);
		this.#problemTimer = setTimeout(() => {
			this.problem = undefined;
		}, PROBLEM_MS);
	}

	/** The caller's own voice joins the recording; it never plays anywhere. */
	#connectMicrophone(capture: Capture): void {
		this.#microphoneNode?.disconnect();
		this.#microphoneNode = undefined;
		if (!this.#microphone || this.#microphone.readyState === 'ended') return;
		const node = capture.context.createMediaStreamSource(new MediaStream([this.#microphone]));
		node.connect(capture.mix);
		this.#microphoneNode = node;
	}

	/** Lets go of the tab capture; the call's microphone itself keeps going. */
	#release(capture: Capture): void {
		if (this.#capture !== capture) return;
		this.#capture = undefined;
		this.#microphoneNode?.disconnect();
		this.#microphoneNode = undefined;
		for (const track of capture.screen.getTracks()) track.stop();
		void capture.context.close().catch(() => undefined);
	}
}

function keepOpen(event: BeforeUnloadEvent): void {
	event.preventDefault();
}

/** Downloads the file to the caller's device. */
function save(file: Blob, name: string): void {
	const url = URL.createObjectURL(file);
	const link = document.createElement('a');
	link.href = url;
	link.download = name;
	link.click();
	// Revoked once the browser has long started the download.
	setTimeout(() => {
		URL.revokeObjectURL(url);
	}, 60_000);
}
