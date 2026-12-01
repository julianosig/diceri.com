//! Text-to-speech adapters.

mod elevenlabs;
mod elevenlabs_voices;
mod inworld;
mod inworld_voices;
mod pcm;
mod provider;

pub use elevenlabs::{ElevenLabsConfig, ElevenLabsTextToSpeech};
pub use elevenlabs_voices::ElevenLabsVoiceCloner;
pub use inworld::{InworldConfig, InworldTextToSpeech};
pub use inworld_voices::InworldVoiceCloner;
pub use provider::TtsProvider;

/// Deletes every listed clone, carrying on past a failure (the first one is reported), so
/// one clone the provider refuses never keeps the rest.
async fn delete_listed(
    cloner: &dyn diceri_application::ports::VoiceCloner,
    listed: Vec<diceri_application::ports::NamedClone>,
) -> Result<usize, diceri_application::ports::VoiceCloneError> {
    let (mut deleted, mut first_error) = (0, None);
    for clone in listed {
        match cloner.delete(&clone.voice).await {
            Ok(()) => deleted += 1,
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }
    first_error.map_or(Ok(deleted), Err)
}
