//! Bounded picture and transport channels between GPUI and its native player worker.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

use gpui::RenderImage;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// Identity of one playback activation; late frames cannot be applied to another video.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct YouTubePlaybackGeneration(pub(super) u64);

/// One transport intent tagged with its owning activation.
#[derive(Debug)]
struct Transport {
    /// Owning playback activation.
    generation: YouTubePlaybackGeneration,
    /// Requested native transport operation.
    control: YouTubePlaybackControl,
}

/// Immutable picture tagged with its playback generation.
pub(super) struct Picture {
    /// Owning activation.
    pub(super) generation: YouTubePlaybackGeneration,
    /// Native BGRA picture.
    pub(super) image: Arc<RenderImage>,
}

/// Transport intent from the app's focused playback view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum YouTubePlaybackControl {
    /// Toggle pause.
    Pause,
    /// Seek backward five seconds.
    SeekBackward,
    /// Seek forward five seconds.
    SeekForward,
    /// Seek to a normalized position within the current video.
    SeekFraction(f32),
    /// Switch to a video track advertised by the current player.
    Quality(i64),
    /// Increase volume five percent.
    Louder,
    /// Decrease volume five percent.
    Quieter,
}

/// Native transport values sampled together by the playback worker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YouTubeTransportState {
    /// Selectable video track IDs and their short-edge resolution in pixels.
    pub qualities: Arc<[(i64, u32)]>,
    /// Video track selected by the player.
    pub selected_track: Option<i64>,
    /// Current media position in seconds.
    pub elapsed: f64,
    /// Media time in seconds up to which the player holds data, zero while unknown.
    pub buffered: f64,
    /// Seekable duration in seconds, zero while unknown.
    pub duration: f64,
    /// Native pause flag.
    pub paused: bool,
    /// Current player volume in percent.
    pub volume: f64,
}

/// Renderer endpoint, retaining at most one pending picture.
#[derive(Debug)]
pub struct YouTubePlayback {
    /// Current activation, shared only to reject late pictures.
    pub(super) generation: Arc<AtomicU64>,
    /// Native transport samples tagged by activation.
    pub(super) samples: async_channel::Receiver<(YouTubePlaybackGeneration, YouTubeTransportState)>,
    /// Immutable decoded pictures from the worker.
    pub(super) frames: async_channel::Receiver<Picture>,
    /// Bounded transport requests to the worker.
    controls: async_channel::Sender<Transport>,
}

/// Native worker endpoint; no credentials or signed URLs cross into the renderer.
#[derive(Debug)]
pub struct YouTubePlayer {
    /// Activation stamped onto each emitted picture.
    generation: Arc<AtomicU64>,
    /// Bounded native transport samples.
    samples: async_channel::Sender<(YouTubePlaybackGeneration, YouTubeTransportState)>,
    /// One pending immutable picture.
    frames: async_channel::Sender<Picture>,
    /// At most eight queued transport requests.
    controls: async_channel::Receiver<Transport>,
}

impl YouTubePlayback {
    /// Send transport with its owning activation; a held key cannot grow the queue.
    pub(super) fn send(&self, control: YouTubePlaybackControl) -> bool {
        let generation = YouTubePlaybackGeneration(self.generation.load(Ordering::Acquire));
        self.controls
            .try_send(Transport {
                generation,
                control,
            })
            .is_ok()
    }

    /// Connect one screen to its session-owned player.
    #[must_use]
    pub fn channel() -> (Self, YouTubePlayer) {
        let generation = Arc::new(AtomicU64::new(0));
        let (sender, samples) = async_channel::bounded(1);
        let (pictures, frames) = async_channel::bounded(1);
        let (controls, input) = async_channel::bounded(8);
        (
            Self {
                samples,
                frames,
                controls,
                generation: Arc::clone(&generation),
            },
            YouTubePlayer {
                generation,
                samples: sender,
                frames: pictures,
                controls: input,
            },
        )
    }
}

impl YouTubePlayer {
    /// Deliver a periodic transport snapshot without blocking playback.
    pub fn sample(&self, generation: YouTubePlaybackGeneration, state: YouTubeTransportState) {
        let _ = self.samples.try_send((generation, state)); // A slow view receives the next sample.
    }

    /// Capture the screen activation that owns this session.
    #[must_use]
    pub fn generation(&self) -> YouTubePlaybackGeneration {
        YouTubePlaybackGeneration(self.generation.load(Ordering::Acquire))
    }

    /// Whether the worker can render a new picture for this bounded channel.
    #[must_use]
    pub fn accepts_frame(&self) -> bool {
        !self.frames.is_full() && !self.frames.is_closed()
    }

    /// Hand an owned native BGRA frame to GPUI without copying its pixels.
    pub fn present(
        &self,
        generation: YouTubePlaybackGeneration,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) {
        if let Some(buffer) = image::RgbaImage::from_raw(width, height, pixels) {
            let picture = RenderImage::new([image::Frame::new(buffer)]);
            let _ = self.frames.try_send(Picture {
                generation,
                image: Arc::new(picture),
            }); // A closing or slower screen may discard a picture.
        }
    }

    /// Receive the next queued transport intent without blocking frame delivery.
    #[must_use]
    pub fn control(&self, generation: YouTubePlaybackGeneration) -> Option<YouTubePlaybackControl> {
        while let Ok(intent) = self.controls.try_recv() {
            if intent.generation == generation {
                return Some(intent.control);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    //! Bounded delivery and generation tagging protect a retained library between videos.
    use super::*;

    /// A slow renderer retains one frame, with opaque pixels and the issuing session identity.
    #[test]
    fn bounds_frames_and_tags_activations() {
        let (view, player) = YouTubePlayback::channel();
        view.generation.store(1, Ordering::Release);
        let pixels = vec![0, 0, 255, 255];
        let allocation = pixels.as_ptr();
        player.present(player.generation(), 1, 1, pixels);
        assert!(!player.accepts_frame());
        player.present(player.generation(), 1, 1, vec![0; 4]);
        assert_eq!(view.frames.len(), 1);
        let picture = view.frames.try_recv().unwrap();
        assert_eq!(picture.generation, YouTubePlaybackGeneration(1));
        assert_eq!(picture.image.as_bytes(0).unwrap().as_ptr(), allocation);
        assert_eq!(picture.image.as_bytes(0), Some([0, 0, 255, 255].as_slice()));
        view.generation.store(2, Ordering::Release);
        assert_ne!(picture.generation, player.generation());
        for _ in 0..8 {
            assert!(view.send(YouTubePlaybackControl::Pause));
        }
        assert!(!view.send(YouTubePlaybackControl::Pause));
        assert_eq!(view.controls.len(), 8);
        assert_eq!(
            player.control(player.generation()),
            Some(YouTubePlaybackControl::Pause)
        );
        view.generation.store(3, Ordering::Release);
        assert!(view.send(YouTubePlaybackControl::SeekForward));
        assert_eq!(
            player.control(player.generation()),
            Some(YouTubePlaybackControl::SeekForward)
        );
        assert_eq!(player.control(player.generation()), None);
    }
}
