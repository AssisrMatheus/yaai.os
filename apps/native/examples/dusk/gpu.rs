//! One persistent compute pipeline on a worker, with a single pending request.
//! screen: docs/screens/dusk.screen.md

use gpui::RenderImage;
use std::sync::Arc;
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
    /// GPU output.
    output: wgpu::Buffer,
    /// CPU-readable copy.
    staging: wgpu::Buffer,
    /// Persistent random fields, written once per seed.
    film: wgpu::Buffer,
    /// Cache key for the generated fields.
    seed: Option<u32>,
}

impl Renderer {
    /// Initialise once before the first dispatch.
    async fn new() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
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
        let (output, staging, film) = Self::buffers(&device, extent)?;
        Ok(Self {
            device,
            queue,
            pipeline,
            output,
            staging,
            film,
            extent,
            seed: None,
        })
    }

    /// Reallocate only when the backing pixel dimensions change.
    fn buffers(
        device: &wgpu::Device,
        [w, h]: Extent,
    ) -> Result<(wgpu::Buffer, wgpu::Buffer, wgpu::Buffer)> {
        let size = u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4);
        let limits = device.limits();
        if size.saturating_mul(4)
            > limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
        {
            return Err("preview exceeds GPU limits".into());
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let output = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let staging = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let film = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size.saturating_mul(4),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Ok((output, staging, film))
    }

    /// Geometry changes invalidate the pixel-addressed film, preserving its seed.
    fn resize(&mut self, extent: Extent) -> Result<()> {
        if self.extent != extent {
            (self.output, self.staging, self.film) = Self::buffers(&self.device, extent)?;
            self.extent = extent;
            self.seed = None;
        }
        Ok(())
    }

    /// Produce exactly one immutable frame.
    fn render(&mut self, inputs: &[f32]) -> Result<image::RgbaImage> {
        let seed = inputs.first().map(|seed| seed.to_bits());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if self.seed != seed {
            let mut init = inputs.to_vec();
            *init.get_mut(34).ok_or("missing cache flag")? = 1.;
            self.dispatch(&init, &mut encoder);
            self.seed = seed;
        }
        self.dispatch(inputs, &mut encoder);
        self.read(encoder)
    }

    /// Both passes use the same entry point and bindings.
    fn dispatch(&self, inputs: &[f32], encoder: &mut wgpu::CommandEncoder) {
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
                    resource: self.output.as_entire_binding(),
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
    /// Copy a finished preview into the GPUI atlas format.
    fn read(&self, mut encoder: wgpu::CommandEncoder) -> Result<image::RgbaImage> {
        encoder.copy_buffer_to_buffer(&self.output, 0, &self.staging, 0, self.output.size());
        let _ = self.queue.submit([encoder.finish()]);
        let slice = self.staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |status| {
            let _ = tx.send(status);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let bytes = slice.get_mapped_range()?.to_vec();
        self.staging.unmap();
        let [w, h] = self.extent.map(u32::from);
        image::RgbaImage::from_raw(w, h, bytes).ok_or_else(|| "invalid frame size".into())
    }
}

/// Return the input identity so late frames cannot overwrite newer edits.
pub(super) type Frame = (Job, Arc<RenderImage>);

/// Channel closure ends the worker when the window closes.
pub(super) fn run(jobs: &async_channel::Receiver<Job>, frames: &async_channel::Sender<Frame>) {
    let Ok(mut renderer) = pollster::block_on(Renderer::new()) else {
        return;
    };
    while let Ok((extent, data)) = jobs.recv_blocking() {
        if renderer.resize(extent).is_err() {
            break;
        }
        let Ok(pixels) = renderer.render(&data) else {
            break;
        };
        let picture = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
        if frames.send_blocking(((extent, data), picture)).is_err() {
            break;
        }
    }
}

/// Hardware smoke test for the static scene contract.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Edit, Model};

    /// Isolate each film contribution on a flat neutral field.
    #[test]
    #[ignore = "requires a compute adapter"]
    fn film_changes_only_with_the_seed() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new())?;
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
    fn repeatable_until_regenerated() -> Result<()> {
        let mut gpu = pollster::block_on(Renderer::new())?;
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
        for style in 0..4 {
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
