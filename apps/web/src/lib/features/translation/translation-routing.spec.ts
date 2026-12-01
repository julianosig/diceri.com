import { describe, expect, it } from 'vitest';
import {
	originalVolume,
	parseTranslatedTrack,
	sameLanguage,
	wantsTranslatedTrack
} from './translation-routing.ts';

describe('parseTranslatedTrack', () => {
	it('reads speaker and language', () => {
		expect(parseTranslatedTrack('tr:p-abc:pt-BR')).toEqual({ speaker: 'p-abc', language: 'pt-BR' });
		expect(parseTranslatedTrack('tr:p-abc:en')).toEqual({ speaker: 'p-abc', language: 'en' });
	});

	it('ignores other track names', () => {
		expect(parseTranslatedTrack('microphone')).toBeUndefined();
		expect(parseTranslatedTrack('tr:p-abc:english')).toBeUndefined();
	});
});

describe('language rules', () => {
	it('matches on the base language', () => {
		expect(sameLanguage('pt-BR', 'pt')).toBe(true);
		expect(sameLanguage('en', 'es')).toBe(false);
	});

	it('silences the original voice of another language: only the translation is heard', () => {
		expect(originalVolume('pt-BR', undefined, 'pt-BR')).toBe(1);
		expect(originalVolume('en', undefined, 'pt-BR')).toBe(0);
	});

	it('takes a speaker not heard yet to speak the language they chose to hear', () => {
		expect(originalVolume(undefined, 'es', 'pt-BR')).toBe(0);
		expect(originalVolume(undefined, 'pt', 'pt-BR')).toBe(1);
		// What was detected wins over what was assumed.
		expect(originalVolume('pt-BR', 'es', 'pt-BR')).toBe(1);
		// Nothing known at all: the voice is heard.
		expect(originalVolume(undefined, undefined, 'pt-BR')).toBe(1);
	});
});

describe('wantsTranslatedTrack', () => {
	const me = { identity: 'me', outputLanguage: 'pt-BR' };

	it('plays translations of others into my language only', () => {
		expect(wantsTranslatedTrack({ speaker: 'bob', language: 'pt-BR' }, me)).toBe(true);
		expect(wantsTranslatedTrack({ speaker: 'bob', language: 'es' }, me)).toBe(false);
	});

	it('never plays my own voice back', () => {
		expect(wantsTranslatedTrack({ speaker: 'me', language: 'pt-BR' }, me)).toBe(false);
	});
});
