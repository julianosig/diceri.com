//! Recognizes a microphone picking up a translation the call is playing through someone's
//! loudspeaker, so it is never translated back to its speaker. The browser's echo
//! cancellation usually removes it; without headphones and with that failing (or turned off),
//! this is what stops a phrase from coming back as an echo.
//!
//! Only translations the agent itself played are remembered, never what people said: a real
//! phrase is never mistaken for the echo of another one.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long after a translation finished playing its echo can still be recognized.
const AFTER: Duration = Duration::from_secs(4);
/// Translations remembered at most.
const KEPT: usize = 64;
/// Share of a phrase's words found in a translation being played that makes it its echo, in
/// tenths (six in ten).
const ECHO_TENTHS: usize = 6;
/// Phrases shorter than this many words are echoes only when they appear whole.
const SHORT: usize = 3;

struct Played {
    id: u64,
    /// Whose words were translated: their own microphone never echoes their translation.
    speaker: String,
    words: Vec<String>,
    /// While `None`, still playing.
    ended: Option<Instant>,
}

#[derive(Default)]
struct State {
    played: VecDeque<Played>,
    next: u64,
}

/// The translations a call is playing or just played.
#[derive(Default)]
pub struct Echoes {
    state: Mutex<State>,
}

impl std::fmt::Debug for Echoes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Echoes").finish_non_exhaustive()
    }
}

impl Echoes {
    /// A translation of `speaker`'s words starts playing; `finished` with the returned id.
    pub fn playing(&self, speaker: &str, text: &str) -> u64 {
        let mut state = self.lock();
        let id = state.next;
        state.next += 1;
        if state.played.len() == KEPT {
            state.played.pop_front();
        }
        state.played.push_back(Played {
            id,
            speaker: speaker.to_owned(),
            words: words(text),
            ended: None,
        });
        id
    }

    /// The translation `id` finished playing.
    pub fn finished(&self, id: u64) {
        if let Some(played) = self.lock().played.iter_mut().find(|p| p.id == id) {
            played.ended = Some(Instant::now());
        }
    }

    /// Whether what `speaker`'s microphone just heard is a translation of someone else
    /// being played (or just played) back through their loudspeaker.
    #[must_use]
    pub fn is_echo(&self, speaker: &str, text: &str) -> bool {
        let heard = words(text);
        if heard.is_empty() {
            return false;
        }
        let now = Instant::now();
        self.lock().played.iter().any(|played| {
            played.speaker != speaker
                && played
                    .ended
                    .is_none_or(|ended| now.duration_since(ended) <= AFTER)
                && echoes(&heard, &played.words)
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Lowercase words without punctuation.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// A short phrase echoes a translation it appears in whole; a longer one when most of its
/// words are the translation's (a recognizer rarely hears an echo word for word).
fn echoes(heard: &[String], played: &[String]) -> bool {
    if heard.len() < SHORT {
        return played.windows(heard.len()).any(|window| window == heard);
    }
    let found = heard.iter().filter(|word| played.contains(word)).count();
    found * 10 >= heard.len() * ECHO_TENTHS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_translation_heard_back_through_another_microphone_is_an_echo() {
        let echoes = Echoes::default();
        let id = echoes.playing(
            "p-ana",
            "I am hearing you first in Portuguese and then in Spanish.",
        );
        // Bob's microphone hears it, a little wrong.
        assert!(echoes.is_echo(
            "p-bob",
            "I'm hearing you first in Portuguese, then in Spanish"
        ));
        echoes.finished(id);
        assert!(echoes.is_echo("p-bob", "hearing you first in Portuguese and then Spanish"));
    }

    #[test]
    fn what_people_really_say_is_never_an_echo() {
        let echoes = Echoes::default();
        echoes.playing(
            "p-ana",
            "The contract is ready for signature tomorrow morning.",
        );
        assert!(!echoes.is_echo("p-bob", "Great, I will read it tonight and call you back."));
        // Ana's own microphone never echoes her own translation.
        assert!(!echoes.is_echo(
            "p-ana",
            "The contract is ready for signature tomorrow morning."
        ));
    }

    #[test]
    fn short_phrases_are_echoes_only_when_they_appear_whole() {
        let echoes = Echoes::default();
        echoes.playing("p-ana", "Agreed. Thank you.");
        assert!(echoes.is_echo("p-bob", "Thank you"));
        assert!(!echoes.is_echo("p-bob", "Thanks"));
    }

    #[test]
    fn an_echo_is_recognized_only_shortly_after_it_played() {
        let echoes = Echoes::default();
        let id = echoes.playing("p-ana", "Let us meet again next week.");
        echoes.finished(id);
        echoes.lock().played[0].ended = Instant::now().checked_sub(AFTER * 2);
        assert!(!echoes.is_echo("p-bob", "Let us meet again next week."));
    }
}
