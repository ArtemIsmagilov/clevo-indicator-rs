//! Shared state between the UI process and the EC worker process.
//!
//! The C version uses a single `mmap(MAP_SHARED | MAP_ANONYMOUS)` block and
//! `volatile` fields. Here the fields are atomics in the same kind of
//! anonymously shared mapping, which is inherited across `fork(2)`.
//!
//! All `unsafe` code is confined to [`Shared::create`]. The resulting
//! [`Shared`] handle is `Copy`, safe to send between threads and valid until
//! the process exits.

use std::sync::atomic::{AtomicI32, Ordering};

const SHARED_SIZE: usize = 4096;

/// Sentinel for "no duty pending/known" in the shared atomics.
///
/// A duty is always in `0..=100`, so a negative value cannot collide with a
/// real 0 % command. The original C code stored `0` for both "none" and a
/// manual 0 %, which made the menu item and the automatic curve ambiguous.
const NO_DUTY: i32 = -1;

fn duty_from_raw(raw: i32) -> Option<i32> {
    (raw >= 0).then_some(raw)
}

fn duty_to_raw(value: Option<i32>) -> i32 {
    value.unwrap_or(NO_DUTY)
}

#[repr(C)]
struct SharedInfo {
    exit: AtomicI32,
    cpu_temp: AtomicI32,
    gpu_temp: AtomicI32,
    fan_duty: AtomicI32,
    fan_rpms: AtomicI32,
    auto_duty: AtomicI32,
    auto_duty_val: AtomicI32,
    manual_next_fan_duty: AtomicI32,
    manual_prev_fan_duty: AtomicI32,
}

// The mapping must be large enough for the whole structure. This is checked at
// compile time so growing `SharedInfo` cannot silently overflow the mapping.
const _: () = assert!(std::mem::size_of::<SharedInfo>() <= SHARED_SIZE);

/// A handle to the shared memory block.
///
/// Must be created in the parent process before `fork(2)`. The child inherits
/// both the mapping and this handle, so both processes observe the same
/// atomics.
#[derive(Clone, Copy)]
pub struct Shared(&'static SharedInfo);

impl Shared {
    /// Allocates and initializes the shared memory block.
    pub fn create() -> std::io::Result<Self> {
        // SAFETY: an anonymous shared mapping of page-aligned memory is
        // created. `SharedInfo` contains only atomics, which are valid for any
        // bit pattern, and the mapping is never unmapped.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                SHARED_SIZE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_ANONYMOUS | libc::MAP_SHARED,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }

        let info_ptr = ptr as *mut SharedInfo;

        // SAFETY: `mmap` returned a suitably aligned, exclusively owned block
        // of at least `size_of::<SharedInfo>()` bytes. Writing a fully
        // initialized value into it is valid.
        unsafe {
            info_ptr.write(SharedInfo {
                exit: AtomicI32::new(0),
                cpu_temp: AtomicI32::new(0),
                gpu_temp: AtomicI32::new(0),
                fan_duty: AtomicI32::new(0),
                fan_rpms: AtomicI32::new(0),
                auto_duty: AtomicI32::new(1),
                auto_duty_val: AtomicI32::new(NO_DUTY),
                manual_next_fan_duty: AtomicI32::new(NO_DUTY),
                manual_prev_fan_duty: AtomicI32::new(NO_DUTY),
            });
        }

        // SAFETY: the pointer was just initialized and remains valid for the
        // rest of the process lifetime.
        Ok(Self(unsafe { &*info_ptr }))
    }

    pub fn exit(&self) -> i32 {
        self.0.exit.load(Ordering::SeqCst)
    }

    pub fn set_exit(&self, value: i32) {
        self.0.exit.store(value, Ordering::SeqCst);
    }

    pub fn cpu_temp(&self) -> i32 {
        self.0.cpu_temp.load(Ordering::SeqCst)
    }

    pub fn set_cpu_temp(&self, value: i32) {
        self.0.cpu_temp.store(value, Ordering::SeqCst);
    }

    pub fn gpu_temp(&self) -> i32 {
        self.0.gpu_temp.load(Ordering::SeqCst)
    }

    pub fn set_gpu_temp(&self, value: i32) {
        self.0.gpu_temp.store(value, Ordering::SeqCst);
    }

    pub fn fan_duty(&self) -> i32 {
        self.0.fan_duty.load(Ordering::SeqCst)
    }

    pub fn set_fan_duty(&self, value: i32) {
        self.0.fan_duty.store(value, Ordering::SeqCst);
    }

    pub fn fan_rpms(&self) -> i32 {
        self.0.fan_rpms.load(Ordering::SeqCst)
    }

    pub fn set_fan_rpms(&self, value: i32) {
        self.0.fan_rpms.store(value, Ordering::SeqCst);
    }

    pub fn auto_duty(&self) -> i32 {
        self.0.auto_duty.load(Ordering::SeqCst)
    }

    pub fn set_auto_duty(&self, value: i32) {
        self.0.auto_duty.store(value, Ordering::SeqCst);
    }

    pub fn auto_duty_val(&self) -> Option<i32> {
        duty_from_raw(self.0.auto_duty_val.load(Ordering::SeqCst))
    }

    pub fn set_auto_duty_val(&self, value: Option<i32>) {
        self.0
            .auto_duty_val
            .store(duty_to_raw(value), Ordering::SeqCst);
    }

    pub fn manual_next_fan_duty(&self) -> Option<i32> {
        duty_from_raw(self.0.manual_next_fan_duty.load(Ordering::SeqCst))
    }

    pub fn set_manual_next_fan_duty(&self, value: Option<i32>) {
        self.0
            .manual_next_fan_duty
            .store(duty_to_raw(value), Ordering::SeqCst);
    }

    pub fn manual_prev_fan_duty(&self) -> Option<i32> {
        duty_from_raw(self.0.manual_prev_fan_duty.load(Ordering::SeqCst))
    }

    pub fn set_manual_prev_fan_duty(&self, value: Option<i32>) {
        self.0
            .manual_prev_fan_duty
            .store(duty_to_raw(value), Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::{duty_from_raw, duty_to_raw, Shared, NO_DUTY};

    #[test]
    fn sentinel_distinguishes_zero_from_none() {
        assert_eq!(duty_from_raw(NO_DUTY), None);
        assert_eq!(duty_from_raw(0), Some(0));
        assert_eq!(duty_from_raw(100), Some(100));
        assert_eq!(duty_to_raw(None), NO_DUTY);
        assert_eq!(duty_to_raw(Some(0)), 0);
    }

    #[test]
    fn shared_duty_fields_round_trip() {
        let shared = Shared::create().unwrap();

        shared.set_manual_next_fan_duty(Some(0));
        assert_eq!(shared.manual_next_fan_duty(), Some(0));
        shared.set_manual_next_fan_duty(None);
        assert_eq!(shared.manual_next_fan_duty(), None);

        shared.set_auto_duty_val(Some(0));
        assert_eq!(shared.auto_duty_val(), Some(0));
        shared.set_auto_duty_val(None);
        assert_eq!(shared.auto_duty_val(), None);

        shared.set_manual_prev_fan_duty(Some(0));
        assert_eq!(shared.manual_prev_fan_duty(), Some(0));
        shared.set_manual_prev_fan_duty(None);
        assert_eq!(shared.manual_prev_fan_duty(), None);
    }
}
