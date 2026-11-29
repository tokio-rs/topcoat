use std::sync::Arc;

use crate::{
    HtmlContext, RegionId,
    buffer::{InstructionPtr, ViewBuffer},
};

/// The location of a string written into a [`ConstBuffer`]'s string storage.
#[derive(Debug, Clone, Copy)]
pub(super) struct StrPtr {
    pub(super) offset: usize,
    pub(super) len: u32,
}

/// The index of an owned view's buffer and entry in a [`ConstBuffer`].
#[derive(Debug, Clone, Copy)]
pub(super) struct ViewPtr(usize);

/// The index of a region id in a [`ConstBuffer`].
#[derive(Debug, Clone, Copy)]
pub(super) struct RegionPtr(usize);

/// The index of a header map in a [`ConstBuffer`].
#[cfg(feature = "http")]
#[derive(Debug, Clone, Copy)]
pub(super) struct HeadersPtr(usize);

/// The constants of a [`ViewBuffer`](crate::buffer::ViewBuffer): the
/// out-of-line operands the instruction sequence refers to by index.
///
/// Instructions are fixed-size, so any operand that does not fit inline, such
/// as a string or a header map, is pushed in here and referenced through a
/// typed pointer.
#[derive(Debug, Default)]
pub(super) struct ConstBuffer {
    strs: String,
    views: Vec<(Arc<ViewBuffer>, InstructionPtr)>,
    regions: Vec<RegionId>,
    #[cfg(feature = "http")]
    headers: Vec<http::HeaderMap>,
}

impl ConstBuffer {
    #[must_use]
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Writes a string to the end of the string storage, escaped or
    /// validated for `context`.
    ///
    /// # Panics
    ///
    /// Panics if the written string is longer than `u32::MAX` bytes, or if
    /// `context` is an ident context and the string contains a character
    /// that could break out of the identifier.
    #[inline]
    pub(super) fn push_str(&mut self, value: &str, context: HtmlContext) -> StrPtr {
        let offset = self.strs.len();
        context.escape(value, &mut self.strs);
        let len = u32::try_from(self.strs.len() - offset)
            .expect("string exceeds the buffer's length limit");
        StrPtr { offset, len }
    }

    #[inline]
    #[must_use]
    pub(super) fn fetch_str(&self, ptr: StrPtr) -> &str {
        &self.strs[ptr.offset..ptr.offset + ptr.len as usize]
    }

    /// Stores the buffer an owned view holds together with the entry of its
    /// instruction block.
    #[inline]
    pub(super) fn push_view(&mut self, buffer: Arc<ViewBuffer>, entry: InstructionPtr) -> ViewPtr {
        self.views.push((buffer, entry));
        ViewPtr(self.views.len() - 1)
    }

    #[inline]
    #[must_use]
    pub(super) fn fetch_view(&self, ptr: ViewPtr) -> (&Arc<ViewBuffer>, InstructionPtr) {
        let (buffer, entry) = &self.views[ptr.0];
        (buffer, *entry)
    }

    #[inline]
    pub(super) fn push_region(&mut self, value: RegionId) -> RegionPtr {
        self.regions.push(value);
        RegionPtr(self.regions.len() - 1)
    }

    #[inline]
    #[must_use]
    pub(super) fn fetch_region(&self, ptr: RegionPtr) -> RegionId {
        self.regions[ptr.0]
    }

    #[cfg(feature = "http")]
    #[inline]
    pub(super) fn push_headers(&mut self, value: http::HeaderMap) -> HeadersPtr {
        self.headers.push(value);
        HeadersPtr(self.headers.len() - 1)
    }

    #[cfg(feature = "http")]
    #[inline]
    #[must_use]
    pub(super) fn fetch_headers(&self, ptr: HeadersPtr) -> &http::HeaderMap {
        &self.headers[ptr.0]
    }

    /// Prints how many operands of each kind the buffer holds.
    #[allow(unused)]
    pub(super) fn print_stats(&self) {
        println!("ConstBuffer {{");
        println!("  strs: {} bytes", self.strs.len());
        println!("  regions: {}", self.regions.len());
        #[cfg(feature = "http")]
        println!("  headers: {}", self.headers.len());
        println!("}}");
    }
}
