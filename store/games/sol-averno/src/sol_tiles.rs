//! Horizontal stripes. The guest, and the host under sol_serial, run the
//! same pixel kernel sequentially. Every submission joins before return.
#[cfg(all(windows, not(sol_serial)))]
mod pool {
    use core::ffi::c_void;
    type Handle = *mut c_void;
    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        fn CreateThreadpoolWork(
            callback: unsafe extern "system" fn(Handle, Handle, Handle),
            context: Handle,
            environment: Handle,
        ) -> Handle;
        fn SubmitThreadpoolWork(work: Handle);
        fn WaitForThreadpoolWorkCallbacks(work: Handle, cancel: i32);
        fn CloseThreadpoolWork(work: Handle);
    }
    struct Job<'a, F> {
        first: usize,
        rgb: &'a mut [u32],
        depth: &'a mut [i32],
        f: &'a F,
    }
    impl<F: Fn(usize, &mut [u32], &mut [i32]) + Sync> Job<'_, F> {
        fn run(&mut self) {
            (self.f)(self.first, self.rgb, self.depth);
        }
    }
    unsafe extern "system" fn invoke<F: Fn(usize, &mut [u32], &mut [i32]) + Sync>(
        _: Handle,
        ctx: Handle,
        _: Handle,
    ) {
        let task = &mut *ctx.cast::<Job<'_, F>>();
        task.run();
    }
    pub fn work<F: Fn(usize, &mut [u32], &mut [i32]) + Sync>(
        p: &mut [u32],
        d: &mut [i32],
        width: usize,
        f: F,
    ) {
        let len = p.len() / width;
        assert!(p.len() == width * len && (d.is_empty() || p.len() == d.len()));
        if len < 80 {
            f(0, p, d);
            return;
        }
        let mut jobs: [Job<'_, F>; 4] = core::array::from_fn(|_| Job {
            first: 0,
            rgb: &mut [],
            depth: &mut [],
            f: &f,
        });
        let mut color = p;
        let mut depth = d;
        for (i, job) in jobs.iter_mut().enumerate() {
            job.first = i * len / 4;
            let n = ((i + 1) * len / 4 - job.first) * width;
            (job.rgb, color) = color.split_at_mut(n);
            if !depth.is_empty() {
                (job.depth, depth) = depth.split_at_mut(n);
            }
        }
        let (main, rest) = jobs.split_first_mut().unwrap();
        let mut handles = [core::ptr::null_mut(); 3];
        // Each job has exclusive slices and a shared Sync closure. The stack
        // storage stays in place until every callback has returned, also
        // when an allocation fails and the caller takes that stripe itself.
        unsafe {
            for (h, job) in handles.iter_mut().zip(rest.iter_mut()) {
                *h = CreateThreadpoolWork(
                    invoke::<F>,
                    core::ptr::from_mut(job).cast(),
                    core::ptr::null_mut(),
                );
                if h.is_null() {
                    job.run()
                } else {
                    SubmitThreadpoolWork(*h)
                }
            }
            main.run();
            for h in handles {
                if !h.is_null() {
                    WaitForThreadpoolWorkCallbacks(h, 0);
                    CloseThreadpoolWork(h);
                }
            }
        }
    }
}
pub fn rows(
    p: &mut [u32],
    d: &mut [i32],
    width: usize,
    f: impl Fn(usize, &mut [u32], &mut [i32]) + Sync,
) {
    #[cfg(all(windows, not(sol_serial)))]
    pool::work(p, d, width, f);
    #[cfg(any(not(windows), sol_serial))]
    {
        let _ = width;
        f(0, p, d);
    }
}
