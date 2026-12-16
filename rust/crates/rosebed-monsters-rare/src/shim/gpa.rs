//! PORT-STUB: `std.mem.Allocator` from the Zig standard library.
//!
//! The ported code only allocates through it when a mob or a path is created
//! or destroyed, so a zero-sized handle over `Box` covers exactly that.

#[derive(Clone, Copy, Debug, Default)]
pub struct Gpa;

impl Gpa {
    pub const global: Gpa = Gpa;

    pub fn create<T>(&self, value: T) -> *mut T {
        Box::into_raw(Box::new(value))
    }

    /// # Safety
    ///
    /// `ptr` must have come from [`Gpa::create`] and not be used afterwards.
    pub unsafe fn destroy<T>(&self, ptr: *mut T) {
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}
