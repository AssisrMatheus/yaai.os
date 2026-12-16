//! One persistent compute pipeline on a worker, with a single pending request.
//! screen: docs/screens/dusk.screen.md

use wgpu::util::DeviceExt as _;

/// Physical pixels in the available preview.
pub(super) type Extent = [u16; 2];
/// Latest requested dimensions and shader parameters.
pub(super) type Job = (Extent, Vec<f32>);
/// The preview has one recovery action for any GPU failure.
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
/// Resources shared across all seeds and parameter edits.
struct Renderer {
    /// Selected hardware.
    device: wgpu::Device,
    /// Submission queue.
    queue: wgpu::Queue,
    /// Compiled shader.
    pipeline: wgpu::ComputePipeline,
    /// Size of the currently allocated preview.
    extent: Extent,
    /// Persistent random fields, written once per seed.
    film: wgpu::Buffer,
    /// Cache key for the generated fields.
    seed: Option<u32>,
}

impl Renderer {
    /// Initialise once before the first dispatch.
    async fn new(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Self> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: surface,
                ..wgpu::RequestAdapterOptions::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::BGRA8UNORM_STORAGE,
                required_limits: wgpu::Limits {
                    max_storage_buffer_binding_size: adapter
                        .limits()
                        .max_storage_buffer_binding_size,
                    max_buffer_size: adapter.limits().max_buffer_size,
                    ..wgpu::Limits::default()
                },
                ..wgpu::DeviceDescriptor::default()
            })
            .await?;
        let shader = device.create_shader_module(wgpu::include_wgsl!("dusk.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &shader,
            entry_point: None,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let extent = [1, 1];
        let film = Self::buffers(&device, extent)?;
        Ok(Self {
            device,
            queue,
            pipeline,
            film,
            extent,
            seed: None,
        })
    }

    /// Reallocate only when the backing pixel dimensions change.
    fn buffers(device: &wgpu::Device, [w, h]: Extent) -> Result<wgpu::Buffer> {
        let size = u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4);
        let limits = device.limits();
        if size.saturating_mul(4)
            > limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
        {
            return Err("preview exceeds GPU limits".into());
        }
        let film = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size.saturating_mul(4),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Ok(film)
    }

    /// Geometry changes invalidate the pixel-addressed film, preserving its seed.
    fn resize(&mut self, extent: Extent) -> Result<()> {
        if self.extent != extent {
            self.film = Self::buffers(&self.device, extent)?;
            self.extent = extent;
            self.seed = None;
        }
        Ok(())
    }

    /// Produce exactly one immutable frame.
    fn encode(&mut self, inputs: &[f32], texture: &wgpu::Texture) -> Result<wgpu::CommandEncoder> {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let seed = inputs.first().map(|seed| seed.to_bits());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if self.seed != seed {
            let mut init = inputs.to_vec();
            *init.get_mut(34).ok_or("missing cache flag")? = 1.;
            self.dispatch(&init, &mut encoder, &view);
            self.seed = seed;
        }
        self.dispatch(inputs, &mut encoder, &view);
        Ok(encoder)
    }

    /// Both passes use the same entry point and bindings.
    fn dispatch(
        &self,
        inputs: &[f32],
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
    ) {
        let mut packed = inputs.to_vec();
        packed.extend(self.extent.map(f32::from));
        let params = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&packed),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.film.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            let [w, h] = self.extent.map(u32::from);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
    }
    /// The Mac live path never creates a CPU-readable texture or buffer.
    #[cfg(any(test, not(target_os = "macos")))]
    fn render(&mut self, inputs: &[f32]) -> Result<image::RgbaImage> {
        let [width, height] = self.extent.map(u32::from);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut encoder = self.encode(inputs, &texture)?;
        let stride = width
            .saturating_mul(4)
            .next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride).saturating_mul(u64::from(height)),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        let _ = self.queue.submit([encoder.finish()]);
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |status| {
            let _ = tx.send(status);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let bytes = slice.get_mapped_range()?;
        let mut image = image::RgbaImage::new(width, height);
        let length = usize::try_from(width.saturating_mul(4))?;
        for (dst, src) in image
            .chunks_exact_mut(length)
            .zip(bytes.chunks_exact(usize::try_from(stride)?))
        {
            dst.copy_from_slice(src.get(..length).ok_or("short GPU row")?);
        }
        Ok(image)
    }
}

/// The worker owns its drawable source for the lifetime of this window.
#[cfg(target_os = "macos")]
pub(super) type Target = (wgpu::Instance, wgpu::Surface<'static>);
/// Other GPUI backends consume a rendered image.
#[cfg(not(target_os = "macos"))]
pub(super) type Target = ();
/// Mac reports submission without handing any pixels to GPUI.
pub(super) type Frame = (Job, Option<std::sync::Arc<gpui::RenderImage>>);

/// Channel closure ends the worker when the window closes.
pub(super) fn run(
    target: Target,
    jobs: &async_channel::Receiver<Job>,
    frames: &async_channel::Sender<Frame>,
) -> Result<()> {
    #[cfg(target_os = "macos")]
    let (instance, surface) = target;
    #[cfg(target_os = "macos")]
    let mut renderer = pollster::block_on(Renderer::new(&instance, Some(&surface)))?;
    #[cfg(not(target_os = "macos"))]
    let mut renderer = {
        let () = target;
        pollster::block_on(Renderer::new(&wgpu::Instance::default(), None))?
    };
    #[cfg(target_os = "macos")]
    let mut configured = None;
    // Keep a paused edit pending if Metal temporarily cannot supply a drawable.
    let mut retry = None;
    loop {
        let job = retry.take().map_or_else(
            || jobs.recv_blocking().ok(),
            |pending| {
                std::thread::sleep(std::time::Duration::from_millis(32));
                match jobs.try_recv() {
                    Ok(newer) => Some(newer),
                    Err(async_channel::TryRecvError::Empty) => Some(pending),
                    Err(async_channel::TryRecvError::Closed) => None,
                }
            },
        );
        let Some((extent, data)) = job else { break };
        renderer.resize(extent)?;
        #[cfg(target_os = "macos")]
        let picture = {
            use wgpu::CurrentSurfaceTexture as FrameStatus;
            if configured != Some(extent) {
                let [width, height] = extent.map(u32::from);
                surface.configure(
                    &renderer.device,
                    &wgpu::SurfaceConfiguration {
                        format: wgpu::TextureFormat::Bgra8Unorm,
                        color_space: wgpu::SurfaceColorSpace::Srgb,
                        usage: wgpu::TextureUsages::STORAGE_BINDING
                            | wgpu::TextureUsages::RENDER_ATTACHMENT,
                        width,
                        height,
                        desired_maximum_frame_latency: 2,
                        present_mode: wgpu::PresentMode::Fifo,
                        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                        view_formats: vec![],
                    },
                );
                configured = Some(extent);
            }
            let frame = match surface.get_current_texture() {
                FrameStatus::Success(frame) | FrameStatus::Suboptimal(frame) => frame,
                FrameStatus::Timeout | FrameStatus::Occluded => {
                    retry = Some((extent, data));
                    continue;
                }
                FrameStatus::Outdated => {
                    configured = None;
                    retry = Some((extent, data));
                    continue;
                }
                FrameStatus::Validation | FrameStatus::Lost => {
                    return Err("lost preview surface".into());
                }
            };
            let encoder = renderer.encode(&data, &frame.texture)?;
            let _ = renderer.queue.submit([encoder.finish()]);
            renderer.queue.present(frame);
            None
        };
        #[cfg(not(target_os = "macos"))]
        let picture = Some(std::sync::Arc::new(gpui::RenderImage::new([
            image::Frame::new(renderer.render(&data)?),
        ])));
        if frames.send_blocking(((extent, data), picture)).is_err() {
            break;
        }
    }
    Ok(())
}

/// Hardware smoke tests for rendering and reproducibility.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Edit, Model};

    #[test]
    #[ignore = "requires a compute adapter"]
    fn film_changes_only_with_the_seed() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new(&wgpu::Instance::default(), None))?;
        gpu.resize([701, 513])?;
        let mut model = Model::default();
        for _ in 0..3 {
            model.update(Edit::Remove);
        }
        for i in 0..24 {
            if model.effects.get(i).is_some_and(|e| e.enabled) {
                model.update(Edit::Toggle(i));
            }
        }
        model.update(Edit::Set(18, 0));
        let flat = gpu.render(&model.inputs())?;
        model.update(Edit::Generate);
        assert!(flat == gpu.render(&model.inputs())?);
        for effect in [12, 14, 16] {
            model.update(Edit::Toggle(effect));
            let baseline = gpu.render(&model.inputs())?;
            assert!(flat != baseline, "missing film contribution {effect}");
            let mut moved = model.inputs();
            if let Some(clocks) = moved.get_mut(26..34) {
                clocks.fill(1.5);
            }
            assert!(baseline == gpu.render(&moved)?, "moving film {effect}");
            model.update(Edit::Generate);
            assert!(
                baseline != gpu.render(&model.inputs())?,
                "unchanged film {effect}"
            );
            model.update(Edit::Toggle(effect));
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires a compute adapter"]
    fn camera_channels_move_independently_and_respect_range() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new(&wgpu::Instance::default(), None))?;
        gpu.resize([413, 281])?;
        let mut model = Model::default();
        for style in 0..5 {
            model.update(Edit::Style(style));
            let still = gpu.render(&model.inputs())?;
            for phase in 28..=30 {
                let mut moving = model.inputs();
                *moving.get_mut(phase).ok_or("camera phase")? = 0.6;
                assert!(
                    still != gpu.render(&moving)?,
                    "style {style}, phase {phase}"
                );
                *moving.get_mut(36).ok_or("camera range")? = 0.;
                assert!(
                    still == gpu.render(&moving)?,
                    "range bypass {style}, phase {phase}"
                );
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires a compute adapter"]
    fn nebula_replays_drifts_and_bypasses() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new(&wgpu::Instance::default(), None))?;
        gpu.resize([621, 357])?;
        let mut model = Model::default();
        let flow = gpu.render(&model.inputs())?;
        let clouds = model.index(20);
        model.update(Edit::Toggle(clouds));
        assert!(flow != gpu.render(&model.inputs())?);
        model.update(Edit::Toggle(clouds));
        assert!(flow == gpu.render(&model.inputs())?);
        model.update(Edit::Style(4));
        let baseline = gpu.render(&model.inputs())?;
        assert!(baseline.pixels().any(|p| p.0 == [0, 0, 0, 255]));
        for row in 20..=22 {
            let control = model.index(row);
            model.update(Edit::Toggle(control));
            assert!(baseline != gpu.render(&model.inputs())?, "row {row}");
            model.update(Edit::Toggle(control));
        }
        let mut moving = model.inputs();
        *moving.get_mut(32).ok_or("current phase")? = 0.7;
        assert!(baseline != gpu.render(&moving)?);
        model.update(Edit::Generate);
        assert!(baseline != gpu.render(&model.inputs())?);
        model.update(Edit::Previous);
        assert!(baseline == gpu.render(&model.inputs())?);
        Ok(())
    }

    #[test]
    #[ignore = "requires a compute adapter"]
    fn repeatable_until_regenerated() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new(&wgpu::Instance::default(), None))?;
        let mut model = Model::default();
        gpu.resize([899, 761])?;
        let first = gpu.render(&model.inputs())?;
        assert!(first == gpu.render(&model.inputs())?);
        assert!(first.pixels().any(|p| p.0 == [0, 0, 0, 255]));
        gpu.resize([761, 899])?;
        assert_eq!(gpu.render(&model.inputs())?.dimensions(), (761, 899));
        gpu.resize([899, 761])?;
        assert!(first == gpu.render(&model.inputs())?);
        let mut later = model.inputs();
        *later.get_mut(26).ok_or("phase")? = 1.;
        assert!(first != gpu.render(&later)?);
        model.update(Edit::Generate);
        assert!(first != gpu.render(&model.inputs())?);
        model.update(Edit::Previous);
        assert!(first == gpu.render(&model.inputs())?);
        model.update(Edit::Generate);
        assert!(first != gpu.render(&model.inputs())?);
        for style in 0..5 {
            model.update(Edit::Style(style));
            let baseline = gpu.render(&model.inputs())?;
            for stop in 0..model.colors.len() {
                let mut changed = model.clone();
                changed.update(Edit::Select(stop));
                changed.update(Edit::Set(4, 0));
                assert!(baseline != gpu.render(&changed.inputs())?);
            }
        }
        for _ in 0..4 {
            model.update(Edit::Remove);
        }
        assert!(first != gpu.render(&model.inputs())?);
        Ok(())
    }
}
