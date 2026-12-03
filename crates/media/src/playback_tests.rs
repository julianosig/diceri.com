//! Playback: the next phrase is prepared while one plays, phrases that wait catch up, and a
//! translation picked up by another microphone is never translated back.

use std::time::Duration;

use super::*;

/// Two phrases in a row, each taking a moment to play.
async fn two_phrases_playing_slowly(conversation: Arc<Conversation>) -> Harness {
    let mut events = phrase("Bom dia a todos");
    events.extend(phrase("Vamos começar a reunião agora"));
    let output = RecordingOutput {
        playing: Duration::from_millis(60),
        ..RecordingOutput::default()
    };
    Harness::run_out(events, &["en"], FakeTts::default(), conversation, output).await
}

#[tokio::test]
async fn a_phrase_waiting_behind_another_is_spoken_faster_to_catch_up() {
    let harness = two_phrases_playing_slowly(Arc::new(Conversation::default())).await;
    // The second phrase was ready while the first played, and caught up.
    let paces = harness.tts.paces.lock().unwrap().clone();
    assert_eq!(paces, vec![SpeechPace::Normal, SpeechPace::CatchUp]);
    // Still heard in order, each once.
    let spoken = harness.output.spoken.lock().unwrap().clone();
    let lengths: Vec<usize> = spoken.iter().map(|(_, _, samples)| *samples).collect();
    assert_eq!(
        lengths,
        vec![
            "[en] Bom dia a todos".len(),
            "[en] Vamos começar a reunião agora".len()
        ]
    );
}

#[tokio::test]
async fn translations_are_remembered_while_they_play_and_just_after() {
    let conversation = Arc::new(Conversation::default());
    let harness = two_phrases_playing_slowly(conversation.clone()).await;
    assert_eq!(harness.output.spoken.lock().unwrap().len(), 2);
    // Bob's microphone hearing them right after is recognized as their echo.
    assert!(
        conversation
            .echoes()
            .is_echo("bob", "Vamos começar a reunião agora")
    );
    assert!(
        !conversation
            .echoes()
            .is_echo("bob", "Can we move it to Friday instead?")
    );
}

#[tokio::test]
async fn an_echo_of_someone_elses_translation_is_never_translated_back() {
    let conversation = Arc::new(Conversation::default());
    // Bob's words are being played to Ana in Portuguese, and her microphone picks them up.
    let playing = conversation.echoes().playing(
        "bob",
        "Eu estou te ouvindo primeiro em português e depois em espanhol",
    );
    let echo = phrase("estou te ouvindo primeiro em português e depois em espanhol");
    let harness = Harness::run_in(echo, &["en"], FakeTts::default(), conversation.clone()).await;
    conversation.echoes().finished(playing);
    assert_eq!(harness.texts(CaptionKind::Original), Vec::<String>::new());
    assert_eq!(harness.output.spoken.lock().unwrap().len(), 0);
}
