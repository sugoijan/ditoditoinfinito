/// A device that keeps what it is told and draws nothing, on any
/// machine.
pub(crate) fn device() -> (wgpu::Device, wgpu::Queue) {
    fn wait<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
    let mut backends = wgpu::InstanceDescriptor::new_without_display_handle();
    backends.backends = wgpu::Backends::NOOP;
    backends.backend_options.noop.enable = true;
    let adapter = wait(wgpu::Instance::new(backends).request_adapter(&Default::default()))
        .expect("the noop adapter");
    wait(adapter.request_device(&Default::default())).expect("its device")
}
