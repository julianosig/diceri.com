//! Recognizes a microphone picking up a translation the call is playing through someone's
//! loudspeaker, so it is never translated back to its speaker. The browser's echo
//! cancellation usually removes it; without headphones and with that failing, this is what
//! stops a phrase from coming back as an echo.
//!
//! An echo is heard while its translation plays: a phrase is one only if it began during that
//! playback and repeats its words in order. A reply begins after the translation it answers,
//! so it is never taken for one, however many words it shares. Only translations the agent
//! itself played are remembered, never what people said.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long after a translation finished playing its echo can still end.
const AFTER: Duration = Duration::from_secs(2);
/// Translations remembered at most.
const KEPT: usize = 64;
/// Share of a phrase's words found, in order, in a translation that makes it its echo, in
/// tenths (seven in ten).
const ECHO_TENTHS: usize = 7;
/// Phrases shorter than this many words are echoes only when they appear whole.
const SHORT: usize = 3;

struct Played {
    id: u64,
    /// Whose words were translated: their own microphone never echoes their translation.
    speaker: String,
    words: Vec<String>,
    started: Instant,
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

/// A translation playing: it counts as finished once this is dropped, also when playback
/// is cut short (its speaker left), so nothing stays "playing" for the rest of the call.
#[derive(Debug)]
pub struct Playing<'a> {
    echoes: &'a Echoes,
    id: u64,
}

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        let mut state = self.echoes.lock();
        if let Some(played) = state.played.iter_mut().find(|p| p.id == self.id) {
            played.ended = Some(Instant::now());
        }
    }
}

impl Echoes {
    /// A translation of `speaker`'s words starts playing until the returned value is dropped.
    pub fn playing(&self, speaker: &str, text: &str) -> Playing<'_> {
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
            started: Instant::now(),
            ended: None,
        });
        drop(state);
        Playing { echoes: self, id }
    }

    /// Whether the phrase `speaker`'s microphone heard, which `began` at that moment and just
    /// ended, is a translation of someone else playing through their loudspeaker.
    #[must_use]
    pub fn is_echo(&self, speaker: &str, text: &str, began: Instant) -> bool {
        let heard = words(text);
        if heard.is_empty() {
            return false;
        }
        let now = Instant::now();
        self.lock().played.iter().any(|played| {
            played.speaker != speaker
                && began >= played.started
                && played
                    .ended
                    .is_none_or(|ended| began <= ended && now.duration_since(ended) <= AFTER)
                && repeats(&heard, &played.words)
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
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

/// A short phrase repeats a translation it appears in whole; a longer one when most of its
/// words are the translation's, in the same order (a recognizer rarely hears an echo word
/// for word).
fn repeats(heard: &[String], played: &[String]) -> bool {
    if heard.len() < SHORT {
        return played.windows(heard.len()).any(|window| window == heard);
    }
    common_in_order(heard, played) * 10 >= heard.len() * ECHO_TENTHS
}

/// How many words of `a` appear in `b` in the same order (longest common subsequence),
/// one row of the table at a time.
fn common_in_order(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0_usize; b.len() + 1];
    for word in a {
        let mut next = Vec::with_capacity(row.len());
        next.push(0);
        for ((other, &diagonal), &above) in b.iter().zip(&row).zip(row.iter().skip(1)) {
            let left = next.last().copied().unwrap_or(0);
            next.push(if word == other {
                diagonal + 1
            } else {
                above.max(left)
            });
        }
        row = next;
    }
    row.last().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYED: &str = "I am hearing you first in Portuguese and then in Spanish.";

    #[test]
    fn a_translation_heard_back_while_it_plays_is_an_echo() {
        let echoes = Echoes::default();
        let playing = echoes.playing("p-ana", PLAYED);
        let began = Instant::now();
        // Bob's microphone hears it, a little wrong.
        let heard = "I'm hearing you first in Portuguese, then in Spanish";
        assert!(echoes.is_echo("p-bob", heard, began));
        drop(playing);
        assert!(echoes.is_echo("p-bob", heard, began));
    }

    #[test]
    fn a_reply_after_the_translation_is_never_an_echo() {
        let echoes = Echoes::default();
        drop(echoes.playing("p-ana", "I can meet on Friday."));
        // Bob answers once it ended, with most of the same words.
        let began = Instant::now();
        assert!(!echoes.is_echo("p-bob", "I cannot meet on Friday.", began));
    }

    #[test]
    fn what_people_really_say_is_never_an_echo() {
        let echoes = Echoes::default();
        let said = "The contract is ready for signature tomorrow.";
        let _playing = echoes.playing("p-ana", said);
        let began = Instant::now();
        assert!(!echoes.is_echo(
            "p-bob",
            "Great, I will read it tonight and call you.",
            began
        ));
        // Ana's own microphone never echoes her own translation.
        assert!(!echoes.is_echo("p-ana", said, began));
        // The same words in another order are not an echo.
        let shuffled = "Tomorrow the signature is ready for contract.";
        assert!(!echoes.is_echo("p-bob", shuffled, began));
    }

    #[test]
    fn short_phrases_are_echoes_only_when_they_appear_whole() {
        let echoes = Echoes::default();
        let _playing = echoes.playing("p-ana", "Agreed. Thank you.");
        let began = Instant::now();
        assert!(echoes.is_echo("p-bob", "Thank you", began));
        assert!(!echoes.is_echo("p-bob", "Thanks", began));
    }

    #[test]
    fn an_echo_is_recognized_only_shortly_after_it_played() {
        let echoes = Echoes::default();
        drop(echoes.playing("p-ana", PLAYED));
        let began = echoes.lock().played[0].started;
        echoes.lock().played[0].ended = Instant::now().checked_sub(AFTER * 2);
        assert!(!echoes.is_echo("p-bob", PLAYED, began));
    }

    #[test]
    fn counts_words_in_order() {
        assert_eq!(common_in_order(&words("a b c d"), &words("a x c d")), 3);
        assert_eq!(common_in_order(&words("d c b a"), &words("a b c d")), 1);
    }
}
