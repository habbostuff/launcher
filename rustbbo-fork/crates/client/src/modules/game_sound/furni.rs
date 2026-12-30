use std::sync::{Arc, Weak};

use ahash::AHashMap;
use sound::decode::Pcm;
use sound::output::{Output, Source, VoiceId};
use sound::pitch::{Envelope, pitched};

use super::loader::{Job, Loader};

struct PitchedSound {
    buffer: Arc<Pcm>,
    voice: Option<VoiceId>,
    envelope: Envelope,
    volume: f32,
}

impl PitchedSound {
    fn play(&mut self, audio: &mut Output) {
        if let Some(voice) = self.voice.take() {
            audio.stop(voice);
        }
        self.envelope.restart();
        self.voice = Some(audio.play(Source::Clip { pcm: self.buffer.clone(), offset: 0.0, loops: 0 }, 0.0));
    }

    fn set_volume(&mut self, volume: f32, audio: &mut Output) {
        self.volume = volume;
        if let Some(voice) = self.voice {
            audio.set_volume(voice, volume);
        }
    }

    fn update(&mut self, dt_ms: f64, audio: &mut Output) {
        if let Some(level) = self.envelope.update(dt_ms, self.volume)
            && let Some(voice) = self.voice
        {
            audio.set_volume(voice, level);
        }
    }

    fn dispose(&mut self, audio: &mut Output) {
        if let Some(voice) = self.voice.take() {
            audio.stop(voice);
        }
    }
}

pub struct FurniSamples {
    loaded: AHashMap<i32, PitchedSound>,
    awaiting: AHashMap<i32, Vec<i32>>,
    cache: AHashMap<i32, Arc<[f32]>>,
    pitched: AHashMap<(i32, u64), Weak<Pcm>>,
    sample_by_object: AHashMap<i32, i32>,
    pitch_by_object: AHashMap<i32, f64>,
    volume: f32,
}

impl Default for FurniSamples {
    fn default() -> Self {
        Self {
            loaded: AHashMap::new(),
            awaiting: AHashMap::new(),
            cache: AHashMap::new(),
            pitched: AHashMap::new(),
            sample_by_object: AHashMap::new(),
            pitch_by_object: AHashMap::new(),
            volume: 1.0,
        }
    }
}

impl FurniSamples {
    pub fn update_volume(&mut self, volume: f32, audio: &mut Output) {
        self.volume = volume;
        for s in self.loaded.values_mut() {
            s.set_volume(volume, audio);
        }
    }

    pub fn update(&mut self, dt_ms: f64, audio: &mut Output) {
        for s in self.loaded.values_mut() {
            s.update(dt_ms, audio);
        }
    }

    pub fn initialized(&mut self, object: i32, sample: i32, pitch: f64, url: impl FnOnce(i32) -> Option<String>, loader: &mut Loader) {
        if sample == -1 {
            return;
        }
        self.pitch_by_object.insert(object, pitch);
        self.add_sample_for_furni(object, sample, url, loader);
    }

    pub fn disposed(&mut self, object: i32, audio: &mut Output) {
        self.remove_sample_for_furni(object, audio);
    }

    pub fn play_sample(&mut self, object: i32, audio: &mut Output) {
        if let Some(s) = self.loaded.get_mut(&object) {
            s.play(audio);
        }
    }

    pub fn set_pitch(&mut self, object: i32, pitch: f64, audio: &mut Output) {
        let Some(&sample) = self.sample_by_object.get(&object).filter(|_| self.loaded.contains_key(&object)) else { return };
        let Some(samples) = self.cache.get(&sample).cloned() else { return };
        let buffer = self.pitched_buffer(sample, pitch, &samples);
        self.pitch_by_object.insert(object, pitch);
        if let Some(sound) = self.loaded.get_mut(&object) {
            sound.dispose(audio);
            sound.buffer = buffer;
        }
        self.pitched.retain(|_, buffer| buffer.strong_count() > 0);
    }

    fn pitched_buffer(&mut self, sample: i32, pitch: f64, samples: &[f32]) -> Arc<Pcm> {
        let key = (sample, pitch.to_bits());
        self.pitched.get(&key).and_then(Weak::upgrade).unwrap_or_else(|| {
            let buffer = Arc::new(Pcm::mono(pitched(samples, pitch)));
            self.pitched.insert(key, Arc::downgrade(&buffer));
            buffer
        })
    }

    fn add_sample_for_furni(&mut self, object: i32, sample: i32, url: impl FnOnce(i32) -> Option<String>, loader: &mut Loader) {
        if self.loaded.contains_key(&object) {
            return;
        }
        self.sample_by_object.insert(object, sample);
        if let Some(samples) = self.cache.get(&sample).cloned() {
            self.load_complete(object, sample, &samples);
            return;
        }
        if let Some(waiting) = self.awaiting.get_mut(&sample) {
            if !waiting.contains(&object) {
                waiting.push(object);
            }
            return;
        }
        self.awaiting.insert(sample, vec![object]);
        match url(sample) {
            Some(url) => {
                loader.request(&Job::Furni(sample), &url);
            }
            None => {
                self.awaiting.remove(&sample);
            }
        }
    }

    fn remove_sample_for_furni(&mut self, object: i32, audio: &mut Output) {
        if let Some(mut s) = self.loaded.remove(&object) {
            s.dispose(audio);
        }
        if let Some(sample) = self.sample_by_object.remove(&object) {
            if let Some(waiting) = self.awaiting.get_mut(&sample) {
                waiting.retain(|&o| o != object);
            }
            if !self.sample_by_object.values().any(|&s| s == sample) {
                self.cache.remove(&sample);
            }
        }
        self.pitch_by_object.remove(&object);
        self.pitched.retain(|_, w| w.strong_count() > 0);
    }

    pub fn sample_loaded(&mut self, sample: i32, pcm: Option<&Pcm>) {
        let waiting = self.awaiting.remove(&sample).unwrap_or_default();
        let Some(pcm) = pcm else { return };
        let objects: Vec<i32> = waiting.into_iter().filter(|o| self.sample_by_object.get(o) == Some(&sample)).collect();
        if objects.is_empty() {
            return;
        }
        let samples: Arc<[f32]> = pcm.channel(0).collect();
        self.cache.insert(sample, samples.clone());
        for object in objects {
            self.load_complete(object, sample, &samples);
        }
    }

    fn load_complete(&mut self, object: i32, sample: i32, samples: &[f32]) {
        if self.sample_by_object.get(&object) != Some(&sample) || self.loaded.contains_key(&object) {
            return;
        }
        let pitch = self.pitch_by_object.get(&object).copied().unwrap_or(1.0);
        let buffer = self.pitched_buffer(sample, pitch, samples);
        self.loaded.insert(object, PitchedSound { buffer, voice: None, envelope: Envelope::default(), volume: self.volume });
    }

    pub fn clear(&mut self, audio: &mut Output) {
        let objects: Vec<i32> = self.sample_by_object.keys().copied().collect();
        for object in objects {
            self.remove_sample_for_furni(object, audio);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loader() -> Loader {
        Loader::new(assets::fetch::Http::new(None))
    }

    #[test]
    fn objects_share_a_sample_until_the_last_one_goes() {
        let (mut samples, mut audio, mut loader) = (FurniSamples::default(), Output::headless(), loader());
        samples.initialized(1, 30, 1.0, |_| None, &mut loader);
        assert!(samples.awaiting.is_empty());
        samples.awaiting.insert(30, vec![1]);
        samples.sample_by_object.insert(1, 30);
        samples.sample_by_object.insert(2, 30);
        samples.awaiting.get_mut(&30).unwrap().push(2);
        samples.sample_loaded(30, Some(&Pcm::mono(vec![0.5; 8])));
        assert_eq!(samples.loaded.len(), 2);
        samples.play_sample(1, &mut audio);
        assert!(samples.loaded[&1].voice.is_some_and(|v| audio.is_playing(v)));
        samples.disposed(1, &mut audio);
        assert!(samples.cache.contains_key(&30));
        samples.disposed(2, &mut audio);
        assert!(samples.cache.is_empty() && samples.loaded.is_empty());
    }

    #[test]
    fn a_new_pitch_changes_the_length_of_the_sample() {
        let (mut samples, mut audio) = (FurniSamples::default(), Output::headless());
        samples.set_pitch(5, 2.0, &mut audio);
        samples.sample_by_object.insert(5, 9);
        samples.cache.insert(9, Arc::from([0.1; 64]));
        samples.load_complete(5, 9, &[0.1; 64]);
        samples.set_pitch(5, 4.0, &mut audio);
        assert_eq!(samples.loaded[&5].buffer.frames(), 16);
        assert_eq!(samples.pitched.len(), 1, "the sample of the old pitch goes");
    }

    #[test]
    fn played_samples_fade_in_after_the_silent_start() {
        let (mut samples, mut audio) = (FurniSamples::default(), Output::headless());
        samples.sample_by_object.insert(5, 9);
        samples.load_complete(5, 9, &[0.1; 64]);
        samples.update(16.0, &mut audio);
        samples.play_sample(5, &mut audio);
        samples.update(20.0, &mut audio);
        samples.update(200.0, &mut audio);
        assert_eq!(samples.loaded[&5].volume, 1.0);
    }
}
