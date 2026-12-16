//! Main-thread bridge between the GPUI view and the preview drawable.
//! screen: docs/screens/dusk.screen.md

use gpui::Window;
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use objc2_quartz_core::{CAMetalLayer, CATransaction};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// GPUI owns the parent. The worker's wgpu surface separately retains this child.
pub(super) struct Preview(Retained<CAMetalLayer>);

impl Preview {
    /// Attach a dedicated drawable without replacing GPUI's own backing layer.
    #[expect(
        unsafe_code,
        reason = "AppKit handle and Metal surface creation require native object pointers"
    )]
    pub(super) fn attach(window: &Window) -> Option<(Self, super::gpu::Target)> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(native) = handle.as_raw() else {
            return None;
        };
        // SAFETY: GPUI lends its live NSView for this handle's lifetime on the
        // main thread. Only its retained layer leaves this borrow.
        let view = unsafe { native.ns_view.cast::<NSView>().as_ref() };
        let parent = view.layer()?;
        let layer = CAMetalLayer::new();
        let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(
            Retained::as_ptr(&layer).cast_mut().cast(),
        );
        let instance = wgpu::Instance::default();
        // SAFETY: the pointer is a live CAMetalLayer. The Metal backend takes
        // its own retain in Surface::from_layer before this call returns.
        let surface = unsafe { instance.create_surface_unsafe(target) }.ok()?;
        parent.addSublayer(&layer);
        Some((Self(layer), (instance, surface)))
    }

    /// Keep the inspector uncovered and suppress implicit Core Animation resizing.
    pub(super) fn layout(&self, window: &Window, failed: bool) {
        let mut bounds = self.0.bounds();
        let size = window.viewport_size();
        bounds.size.width = f64::from((f32::from(size.width) - super::PANEL).max(1.));
        bounds.size.height = f64::from(f32::from(size.height));
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.0.setContentsScale(f64::from(window.scale_factor()));
        self.0.setFrame(bounds);
        self.0.setHidden(failed);
        CATransaction::commit();
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        self.0.removeFromSuperlayer();
    }
}
