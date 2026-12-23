//! Device playback is optional. All waveforms are original Rust-generated PCM.
use super::{deck::Deck, Session};
use bevy::{
    audio::{AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, Volume},
    prelude::*,
};
use incursion::soundscape::Sound;

#[derive(Resource)]
pub struct AudioBank {
    command: Handle<AudioSource>,
    crisis: Handle<AudioSource>,
    collapse: Handle<AudioSource>,
    conclusion: Handle<AudioSource>,
}
#[derive(Component)]
pub struct Ambient;
#[derive(Component)]
pub struct Cue(f64);
#[derive(Default)]
pub struct Memory {
    revision: Option<u64>,
    decisions: usize,
    lost: u64,
    crisis: Option<usize>,
    finished: bool,
}
pub fn setup(mut c: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut source = |s: Sound| {
        assets.add(AudioSource {
            bytes: s.wav().into(),
        })
    };
    let ambient = source(Sound::Ambient);
    c.spawn((
        Ambient,
        AudioPlayer::new(ambient),
        PlaybackSettings::LOOP.with_volume(Volume::new(0.18)),
    ));
    c.insert_resource(AudioBank {
        command: source(Sound::Command),
        crisis: source(Sound::Crisis),
        collapse: source(Sound::Collapse),
        conclusion: source(Sound::Conclusion),
    });
}
pub fn update(
    mut c: Commands,
    bank: Res<AudioBank>,
    s: Res<Session>,
    d: Res<Deck>,
    time: Res<Time>,
    mut memory: Local<Memory>,
    ambience: Query<&AudioSink, With<Ambient>>,
    cues: Query<(Entity, &Cue, Option<&AudioSink>)>,
) {
    let now = time.elapsed_secs_f64();
    for sink in &ambience {
        sink.set_volume(if d.muted { 0. } else { 0.18 });
    }
    for (e, cue, sink) in &cues {
        if now > cue.0 || d.muted || d.menu || s.replay.is_some() {
            c.entity(e).despawn();
        } else if let Some(sink) = sink {
            sink.set_volume(0.30);
        }
    }
    let sim = s.campaign.simulation();
    let crisis = sim.story().and_then(|st| st.pending_crisis()).map(|c| c.id);
    let next = Memory {
        revision: Some(s.revision),
        decisions: s.campaign.decisions().len(),
        lost: sim.lost_millions(),
        crisis,
        finished: sim.campaign_finished(),
    };
    if memory.revision == next.revision && !d.muted && !d.menu && s.replay.is_none() {
        let sound = if next.finished && !memory.finished {
            Some(&bank.conclusion)
        } else if next.lost > memory.lost {
            Some(&bank.collapse)
        } else if next.crisis.is_some() && next.crisis != memory.crisis {
            Some(&bank.crisis)
        } else if next.decisions > memory.decisions {
            Some(&bank.command)
        } else {
            None
        };
        // Reclaim orphaned cues even if a platform has no audio output.
        if let Some(sound) = sound {
            if cues.iter().count() < 4 {
                c.spawn((
                    Cue(now + 4.),
                    AudioPlayer::new(sound.clone()),
                    PlaybackSettings::DESPAWN.with_volume(Volume::new(0.30)),
                ));
            }
        }
    }
    *memory = next;
}
