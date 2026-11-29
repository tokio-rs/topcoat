#[cfg(feature = "http")]
use crate::buffer::HeadersPtr;
use crate::buffer::{InstructionPtr, RegionPtr, ViewPtr};

#[derive(Debug, Clone)]
pub(super) enum Instruction {
    /// Jump into a nested block, returning here at its [`Ret`](Self::Ret).
    Call { entry: InstructionPtr },
    /// Return back to the previous call instruction, if any.
    Ret,
    /// Execute a spliced owned view's block in the buffer it carries.
    ViewHandle { ptr: ViewPtr },

    /// Finished output in the buffer's string storage, copied verbatim.
    ///
    /// The location is inlined instead of held as a
    /// [`StrPtr`](crate::buffer::StrPtr), whose trailing padding would push
    /// the variant past the instruction size limit.
    #[non_exhaustive]
    Str { offset: usize, len: u32 },

    /// The start of a region.
    RegionStart { ptr: RegionPtr },
    /// The end of a region.
    RegionEnd { ptr: RegionPtr },

    /// A response status code recorded at render time; renders no content.
    #[cfg(feature = "http")]
    #[non_exhaustive]
    StatusCode(http::StatusCode),
    /// Response headers recorded at render time; renders no content.
    #[cfg(feature = "http")]
    #[non_exhaustive]
    Headers { ptr: HeadersPtr },
}

const _: () = {
    assert!(
        !std::mem::needs_drop::<Instruction>(),
        "instruction should not require Drop to improve performance"
    );
    assert!(
        std::mem::size_of::<Instruction>() <= 16,
        "instruction should not exceed 16 bytes"
    );
};
