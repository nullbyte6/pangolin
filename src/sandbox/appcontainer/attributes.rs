//! Extended attributes for process creation.

use std::{ffi::c_void, marker::PhantomData, mem::size_of_val};

use windows::{
    Win32::System::Threading::{
        DeleteProcThreadAttributeList, InitializeProcThreadAttributeList,
        LPPROC_THREAD_ATTRIBUTE_LIST, UpdateProcThreadAttribute,
    },
    core::Result,
};

/// Attribute list that borrows its values, because the system only keeps pointers to them.
pub struct Attributes<'a> {
    /// Aligned memory that holds the list.
    buffer: Vec<usize>,
    /// Ties the list to the lifetime of its values.
    values: PhantomData<&'a ()>,
}

impl<'a> Attributes<'a> {
    /// Allocates a list for the given number of attributes.
    ///
    /// The first call only reports the required size, so its error is expected.
    pub fn new(count: u32) -> Result<Self> {
        let mut size: usize = 0;
        let _: Result<()> =
            unsafe { InitializeProcThreadAttributeList(None, count, None, &mut size) };
        let mut buffer: Vec<usize> = vec![0; size.div_ceil(size_of::<usize>())];
        let list: LPPROC_THREAD_ATTRIBUTE_LIST =
            LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
        unsafe { InitializeProcThreadAttributeList(Some(list), count, None, &mut size)? };
        Ok(Self {
            buffer,
            values: PhantomData,
        })
    }

    /// Sets an attribute to the given values.
    pub fn set<T>(&mut self, attribute: u32, values: &'a [T]) -> Result<()> {
        self.update(attribute, values.as_ptr().cast(), size_of_val(values))
    }

    /// Sets an attribute whose value is the handle itself and not a pointer to it.
    pub fn set_handle(&mut self, attribute: u32, handle: isize) -> Result<()> {
        self.update(attribute, handle as *const c_void, size_of::<isize>())
    }

    /// Stores a value in the list. The pointer must be valid for the lifetime of the list.
    fn update(&mut self, attribute: u32, value: *const c_void, size: usize) -> Result<()> {
        unsafe {
            UpdateProcThreadAttribute(
                self.list(),
                0,
                attribute as usize,
                Some(value),
                size,
                None,
                None,
            )
        }
    }

    /// Returns the pointer that process creation expects.
    pub fn list(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.buffer.as_mut_ptr().cast())
    }
}

impl Drop for Attributes<'_> {
    /// Releases the list before its memory is freed.
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}
