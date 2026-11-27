use topcoat_core::context::Cx;

use crate::{
    Formatter,
    buffer::{Instruction, InstructionPtr, StrPtr, ViewBuffer},
};

/// Executes a view's instruction block into a [`Formatter`].
///
/// Execution starts at the view's entry, descends into nested views through
/// [`Call`](Instruction::Call) instructions, and finishes when a
/// [`Ret`](Instruction::Ret) is reached with an empty call stack.
pub(super) struct Renderer<'a> {
    buffer: &'a ViewBuffer,
    ptr: InstructionPtr,
    stack: Vec<InstructionPtr>,
}

impl<'a> Renderer<'a> {
    #[must_use]
    pub(super) fn new(buffer: &'a ViewBuffer, entry: InstructionPtr) -> Self {
        Self {
            buffer,
            ptr: entry,
            stack: Vec::new(),
        }
    }

    /// Executes instructions from the entry until the block returns.
    pub(super) fn execute(&mut self, cx: &Cx, f: &mut Formatter<'_>) {
        use std::fmt::Write;

        let consts = self.buffer.consts();
        loop {
            let instruction = self.buffer.instruction(self.ptr);
            self.ptr.increment();

            match instruction {
                Instruction::Call { entry } => {
                    self.stack.push(self.ptr);
                    self.ptr = *entry;
                }
                Instruction::Ret => match self.stack.pop() {
                    Some(ptr) => self.ptr = ptr,
                    None => break,
                },
                Instruction::ViewHandle { ptr } => {
                    let (buffer, entry) = consts.fetch_view(*ptr);
                    Renderer::new(buffer, entry).execute(cx, f);
                }

                Instruction::PromotedStr { value, context } => {
                    context.escape(value, f.buf());
                }
                Instruction::StaticStr { ptr, context } => {
                    context.escape(consts.fetch_static_str(*ptr), f.buf());
                }
                Instruction::Str {
                    offset,
                    len,
                    context,
                } => {
                    let ptr = StrPtr {
                        offset: *offset,
                        len: *len,
                    };
                    context.escape(consts.fetch_str(ptr), f.buf());
                }
                Instruction::String { ptr, context } => {
                    context.escape(consts.fetch_string(*ptr), f.buf());
                }

                Instruction::RegionStart { ptr } => {
                    let region = consts.fetch_region(*ptr);
                    f.write_str("<!--::topcoat::region::start(");
                    write!(f, "{region}").unwrap();
                    f.write_str(")-->");
                }
                Instruction::RegionEnd { ptr } => {
                    let region = consts.fetch_region(*ptr);
                    f.write_str("<!--::topcoat::region::end(");
                    write!(f, "{region}").unwrap();
                    f.write_str(")-->");
                }

                #[cfg(feature = "http")]
                Instruction::StatusCode(status_code) => f.record_status_code(*status_code),
                #[cfg(feature = "http")]
                Instruction::Headers { ptr } => {
                    f.record_headers(consts.fetch_headers(*ptr).clone());
                }
            }
        }
    }
}
