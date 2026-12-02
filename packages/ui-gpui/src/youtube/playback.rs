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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum YouTubePlaybackControl {
    /// Toggle pause.
    Pause,
    /// Seek backward five seconds.
    SeekBackward,
    /// Seek forward five seconds.
    SeekForward,
    /// Increase volume five percent.
    Louder,
    /// Decrease volume five percent.
    Quieter,
}

/// Renderer endpoint, retaining at most one pending picture.
#[derive(Debug)]
pub struct YouTubePlayback {
    /// Current activation, shared only to reject late pictures.
    pub(super) generation: Arc<AtomicU64>,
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
    /// One pending immutable picture.
    frames: async_channel::Sender<Picture>,
    /// At most eight queued transport requests.
    controls: async_channel::Receiver<Transport>,
}

impl YouTubePlayback {
    /// Send transport with its owning activation; a held key cannot grow the queue.
    pub(super) fn send(&self, control: YouTubePlaybackControl) {
        let generation = YouTubePlaybackGeneration(self.generation.load(Ordering::Acquire));
        let _ = self.controls.try_send(Transport {
            generation,
            control,
        }); // Drop excess input or an action after worker disposal.
    }

    /// Connect one screen to its session-owned player.
    #[must_use]
    pub fn channel() -> (Self, YouTubePlayer) {
        let generation = Arc::new(AtomicU64::new(0));
        let (pictures, frames) = async_channel::bounded(1);
        let (controls, input) = async_channel::bounded(8);
        (
            Self {
                frames,
                controls,
                generation: Arc::clone(&generation),
            },
            YouTubePlayer {
                generation,
                frames: pictures,
                controls: input,
            },
        )
    }
}

impl YouTubePlayer {
    /// Capture the screen activation that owns this session.
    #[must_use]
    pub fn generation(&self) -> YouTubePlaybackGeneration {
        YouTubePlaybackGeneration(self.generation.load(Ordering::Acquire))
    }

    /// Publish a BGRA picture off the UI thread; a slow renderer drops excess frames.
    pub fn present(
        &self,
        generation: YouTubePlaybackGeneration,
        width: u32,
        height: u32,
        pixels: &[u32],
    ) {
        if self.frames.is_full() || self.frames.is_closed() {
            return;
        }
        let mut bytes = Vec::with_capacity(pixels.len().saturating_mul(4));
        for pixel in pixels {
            let [blue, green, red, _] = pixel.to_ne_bytes();
            bytes.extend_from_slice(&[blue, green, red, 255]);
        }
        if let Some(buffer) = image::RgbaImage::from_raw(width, height, bytes) {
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
        player.present(
            player.generation(),
            1,
            1,
            &[u32::from_ne_bytes([0, 0, 255, 0])],
        );
        player.present(player.generation(), 1, 1, &[0]);
        assert_eq!(view.frames.len(), 1);
        let picture = view.frames.try_recv().unwrap();
        assert_eq!(picture.generation, YouTubePlaybackGeneration(1));
        assert_eq!(picture.image.as_bytes(0), Some([0, 0, 255, 255].as_slice()));
        view.generation.store(2, Ordering::Release);
        assert_ne!(picture.generation, player.generation());
        for _ in 0..8 {
            view.send(YouTubePlaybackControl::Pause);
        }
        view.send(YouTubePlaybackControl::Pause);
        assert_eq!(view.controls.len(), 8);
        assert_eq!(
            player.control(player.generation()),
            Some(YouTubePlaybackControl::Pause)
        );
        view.generation.store(3, Ordering::Release);
        view.send(YouTubePlaybackControl::SeekForward);
        assert_eq!(
            player.control(player.generation()),
            Some(YouTubePlaybackControl::SeekForward)
        );
        assert_eq!(player.control(player.generation()), None);
    }
}
