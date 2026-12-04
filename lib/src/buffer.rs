// Copyright 2022 The ChromiumOS Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Wrappers and helpers around `VABuffer`s.

mod av1;
mod enc_jpeg;
mod enc_misc;
mod h264;
mod hevc;
mod jpeg_baseline;
mod mpeg2;
mod proc_pipeline;
mod vp8;
mod vp9;

pub use av1::*;
pub use enc_jpeg::*;
pub use enc_misc::*;
pub use h264::*;
pub use hevc::*;
pub use jpeg_baseline::*;
pub use mpeg2::*;
pub use proc_pipeline::*;
pub use vp8::*;
pub use vp9::*;

use std::rc::Rc;

use log::error;

use crate::Context;
use crate::VaError;
use crate::bindings;
use crate::va_check;

/// Wrapper type representing a buffer created with `vaCreateBuffer`.
pub struct Buffer {
    context: Rc<Context>,
    id: bindings::VABufferID,
    type_: bindings::VABufferType::Type,
    /// Size in bytes of a buffer created with [`Context::create_slice_data_buffer_with_capacity`],
    /// `None` for every other buffer.
    capacity: Option<usize>,
    /// Resources that must stay alive until `Buffer` is dropped. Populated only for specific
    /// `BufferType` variants. See `BufferBackingData`.
    _backing_data: Option<Box<BufferBackingData>>,
}

impl Buffer {
    /// Creates a slice data buffer of `capacity` bytes without initial contents. This is just a
    /// helper for [`Context::create_slice_data_buffer_with_capacity`].
    pub(crate) fn new_slice_data_with_capacity(
        context: Rc<Context>,
        capacity: usize,
    ) -> Result<Self, VaError> {
        let mut buffer_id = 0;
        let buffer_type = bindings::VABufferType::VASliceDataBufferType;

        // SAFETY: `context` represents a valid `VAContext`, and passing a null data pointer
        // asks the driver to allocate the buffer without copying anything into it.
        unsafe {
            va_check!(bindings::vaCreateBuffer(
                context.display().handle(),
                context.id(),
                buffer_type,
                capacity as u32,
                1,
                std::ptr::null_mut(),
                &mut buffer_id,
            ))?;
        }

        Ok(Self {
            context,
            id: buffer_id,
            type_: buffer_type,
            capacity: Some(capacity),
            _backing_data: None,
        })
    }

    /// Returns the size in bytes of a buffer created with
    /// [`Context::create_slice_data_buffer_with_capacity`], and `None` for every other buffer.
    pub fn capacity(&self) -> Option<usize> {
        self.capacity
    }

    /// Copies `data` to the start of a buffer created with
    /// [`Context::create_slice_data_buffer_with_capacity`], so that the same buffer can be
    /// submitted again without a `vaCreateBuffer` call per frame. Bytes past `data.len()` keep
    /// their previous contents.
    ///
    /// Fails if `data` does not fit in the buffer, or if the buffer was not created with
    /// [`Context::create_slice_data_buffer_with_capacity`].
    pub fn write_slice_data(&mut self, data: &[u8]) -> Result<(), VaError> {
        if !self.capacity.is_some_and(|capacity| data.len() <= capacity) {
            // The constant is non-zero, so the conversion cannot fail.
            return Err(VaError::non_va_func(
                std::num::NonZeroI32::new(bindings::VA_STATUS_ERROR_INVALID_PARAMETER as i32)
                    .unwrap(),
            ));
        }

        let mut addr = std::ptr::null_mut();

        // SAFETY: `self` represents a valid buffer and `addr` is a valid out pointer.
        unsafe {
            va_check!(bindings::vaMapBuffer(self.context.display().handle(), self.id, &mut addr))?;
        }

        // SAFETY: The mapping is as long as the buffer's capacity, which is at least
        // `data.len()`, and it cannot overlap the borrowed `data`.
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), addr as *mut u8, data.len());
        }

        // SAFETY: `self` represents a valid, currently mapped buffer.
        unsafe { va_check!(bindings::vaUnmapBuffer(self.context.display().handle(), self.id)) }
    }

    /// Creates a new buffer by wrapping a `vaCreateBuffer` call. This is just a helper for
    /// [`Context::create_buffer`]. For buffer types whose C structs contain pointers to
    /// sub-allocations, `Buffer` retains those resources until `Buffer` is dropped.
    pub(crate) fn new(context: Rc<Context>, mut type_: BufferType) -> Result<Self, VaError> {
        let mut buffer_id = 0;

        /* we send all slices parameters as a single array in H264, AV1 */
        let nb_elements = match type_ {
            BufferType::SliceParameter(SliceParameter::H264(ref mut params)) => {
                params.inner_mut().len()
            }
            BufferType::SliceParameter(SliceParameter::AV1(ref mut params)) => {
                params.inner_mut().len()
            }
            _ => 1,
        };

        let (ptr, size) = match type_ {
            BufferType::PictureParameter(ref mut picture_param) => match picture_param {
                PictureParameter::MPEG2(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::VP8(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::VP9(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::HEVCRext(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::HEVCScc(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::AV1(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::JPEGBaseline(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                PictureParameter::EncJPEG(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::SliceParameter(ref mut slice_param) => match slice_param {
                SliceParameter::MPEG2(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::VP8(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::VP9(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::H264(wrapper) => (
                    wrapper.inner_mut().as_mut_ptr() as *mut std::ffi::c_void,
                    std::mem::size_of::<bindings::VASliceParameterBufferH264>(),
                ),
                SliceParameter::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::HEVCRext(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::AV1(wrapper) => (
                    wrapper.inner_mut().as_mut_ptr() as *mut std::ffi::c_void,
                    std::mem::size_of::<bindings::VASliceParameterBufferAV1>(),
                ),
                SliceParameter::JPEGBaseline(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                SliceParameter::EncJpeg(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::IQMatrix(ref mut iq_matrix) => match iq_matrix {
                IQMatrix::MPEG2(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                IQMatrix::VP8(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                IQMatrix::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                IQMatrix::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                IQMatrix::JPEGBaseline(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::HuffmanTable(ref mut huffman_table) => match huffman_table {
                HuffmanTable::JPEGBaseline(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::Probability(ref mut wrapper) => (
                wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                std::mem::size_of_val(wrapper.inner_mut()),
            ),

            BufferType::SliceData(ref mut data) => {
                (data.as_mut_ptr() as *mut std::ffi::c_void, data.len())
            }

            BufferType::EncSequenceParameter(ref mut seq_param) => match seq_param {
                EncSequenceParameter::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSequenceParameter::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSequenceParameter::VP8(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSequenceParameter::VP9(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSequenceParameter::AV1(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::EncPictureParameter(ref mut picture_param) => match picture_param {
                EncPictureParameter::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncPictureParameter::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncPictureParameter::VP8(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncPictureParameter::VP9(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncPictureParameter::AV1(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::EncSliceParameter(ref mut slice_param) => match slice_param {
                EncSliceParameter::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSliceParameter::HEVC(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncSliceParameter::AV1(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::EncMacroblockParameterBuffer(ref mut mb_param) => match mb_param {
                EncMacroblockParameterBuffer::H264(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },

            BufferType::EncCodedBuffer(size) => (std::ptr::null_mut(), size),

            BufferType::EncMiscParameter(ref mut enc_misc_param) => match enc_misc_param {
                EncMiscParameter::FrameRate(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::RateControl(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::MaxSliceSize(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::MaxFrameSize(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::SkipFrame(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::HRD(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::QualityLevel(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
                EncMiscParameter::Quantization(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },
            BufferType::ProcPipelineParameter(ref mut proc_pipeline_param) => (
                proc_pipeline_param.inner_mut() as *mut _ as *mut std::ffi::c_void,
                std::mem::size_of_val(proc_pipeline_param.inner_mut()),
            ),
            BufferType::QMatrix(ref mut q_matrix) => match q_matrix {
                QMatrix::JPEG(wrapper) => (
                    wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                    std::mem::size_of_val(wrapper.inner_mut()),
                ),
            },
            BufferType::EncPackedHeaderParameter(ref mut wrapper) => (
                wrapper.inner_mut() as *mut _ as *mut std::ffi::c_void,
                std::mem::size_of_val(wrapper.inner_mut()),
            ),
            BufferType::EncPackedHeaderData(ref data) => {
                (data.as_ptr() as *mut std::ffi::c_void, data.len())
            }
            BufferType::EncryptionParameters(ref mut c_param) => {
                (c_param as *mut _ as *mut std::ffi::c_void, std::mem::size_of_val(c_param))
            }
            BufferType::ProtectedSliceDataBuffer(ref mut data) => {
                (data.as_mut_ptr() as *mut std::ffi::c_void, data.len())
            }
            #[cfg(feature = "intel-protected-content-headers")]
            BufferType::CencStatusParameterBuffer(ref mut c_param) => {
                (c_param as *mut _ as *mut std::ffi::c_void, std::mem::size_of_val(c_param))
            }
        };

        let buffer_type = type_.inner();

        // SAFETY: `context` represents a valid `VAContext`. `ptr` and `size` are also ensured to
        // be correct, as `ptr` is just a cast to `*c_void` from a Rust struct, and `size` is
        // computed from `std::mem::size_of_val`.
        unsafe {
            va_check!(bindings::vaCreateBuffer(
                context.display().handle(),
                context.id(),
                buffer_type,
                size as u32,
                nb_elements as u32,
                ptr,
                &mut buffer_id,
            ))?;
        }

        let backing_data = match type_ {
            BufferType::ProcPipelineParameter(proc_pipeline_param) => {
                Some(Box::new(BufferBackingData::ProcPipelineParameter(proc_pipeline_param)))
            }
            BufferType::PictureParameter(PictureParameter::AV1(picture_param)) => {
                Some(Box::new(BufferBackingData::PictureParameterAV1(picture_param)))
            }
            _ => None,
        };

        Ok(Self {
            context,
            id: buffer_id,
            type_: buffer_type,
            capacity: None,
            _backing_data: backing_data,
        })
    }

    /// Convenience function to return a `VABufferID` vector from a slice of `Buffer`s in order to
    /// easily interface with the C API where a buffer array might be needed.
    pub fn as_id_vec(buffers: &[Self]) -> Vec<bindings::VABufferID> {
        buffers.iter().map(|buffer| buffer.id).collect()
    }
}

/// A borrowed version of `BufferType` that avoids copying data.
pub enum BorrowedBufferType<'a> {
    /// Abstraction over `VASliceDataBufferType` that uses borrowed data.
    SliceData(&'a [u8]),
    /// Abstraction over `VAEncPackedHeaderDataBufferType` that uses borrowed data.
    EncPackedHeaderData(&'a [u8]),
    /// Abstraction over `VAProtectedSliceDataBufferType` that uses borrowed data.
    ProtectedSliceDataBuffer(&'a [u8]),
}

impl<'a> BorrowedBufferType<'a> {
    /// Returns the inner FFI buffer type.
    pub(crate) fn inner(&self) -> bindings::VABufferType::Type {
        match self {
            BorrowedBufferType::SliceData(_) => bindings::VABufferType::VASliceDataBufferType,
            BorrowedBufferType::EncPackedHeaderData(_) => {
                bindings::VABufferType::VAEncPackedHeaderDataBufferType
            }
            BorrowedBufferType::ProtectedSliceDataBuffer(_) => {
                bindings::VABufferType::VAProtectedSliceDataBufferType
            }
        }
    }
}

impl Buffer {
    /// Creates a new buffer from a `BorrowedBufferType`.
    pub(crate) fn new_borrowed(
        context: Rc<Context>,
        type_: BorrowedBufferType,
    ) -> Result<Self, VaError> {
        let mut buffer_id = 0;

        let nb_elements = 1;

        let buffer_type = type_.inner();
        let (ptr, size) = match type_ {
            BorrowedBufferType::SliceData(data) => {
                (data.as_ptr() as *mut std::ffi::c_void, data.len())
            }
            BorrowedBufferType::EncPackedHeaderData(data) => {
                (data.as_ptr() as *mut std::ffi::c_void, data.len())
            }
            BorrowedBufferType::ProtectedSliceDataBuffer(data) => {
                (data.as_ptr() as *mut std::ffi::c_void, data.len())
            }
        };

        // SAFETY: `context` represents a valid `VAContext`. `ptr` and `size` are also ensured to
        // be correct.
        unsafe {
            va_check!(bindings::vaCreateBuffer(
                context.display().handle(),
                context.id(),
                buffer_type,
                size as u32,
                nb_elements as u32,
                ptr,
                &mut buffer_id,
            ))?;
        }

        Ok(Self { context, id: buffer_id, type_: buffer_type, capacity: None, _backing_data: None })
    }

    /// Returns the VA buffer type of this buffer.
    pub fn buffer_type(&self) -> bindings::VABufferType::Type {
        self.type_
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: `self` represents a valid buffer created with `vaCreateBuffer`.
        let status = unsafe {
            va_check!(bindings::vaDestroyBuffer(self.context.display().handle(), self.id,))
        };

        if let Err(e) = status {
            error!("vaDestroyBuffer failed: {e}");
        }
    }
}

#[allow(dead_code, reason = "Retain data until Buffer::drop")]
enum BufferBackingData {
    /// The backing data for ProcPipelineParameterBuffer.
    ProcPipelineParameter(proc_pipeline::ProcPipelineParameterBuffer),
    /// The backing data for PictureParameterBufferAV1.
    PictureParameterAV1(av1::PictureParameterBufferAV1),
    // TODO(b/591953689): Add VAEncryptionParameters.
}

/// Abstraction over `VABufferType`s.
pub enum BufferType {
    /// Abstraction over `VAPictureParameterBufferType`. Needed for MPEG2, VP8, VP9, H264, JPEGBaseline.
    PictureParameter(PictureParameter),
    /// Abstraction over `VASliceParameterBufferType`. Needed for MPEG2, VP8, VP9, H264, JPEGBaseline.
    SliceParameter(SliceParameter),
    /// Abstraction over `VAIQMatrixBufferType`. Needed for VP8, H264, JPEGBaseline.
    IQMatrix(IQMatrix),
    /// Abstraction over `HuffmanTableBufferType`. Needed for JPEGBaseline.
    HuffmanTable(HuffmanTable),
    /// Abstraction over `VAProbabilityDataBufferType`. Needed for VP8.
    Probability(vp8::ProbabilityDataBufferVP8),
    /// Abstraction over `VASliceDataBufferType`. Needed for VP9, H264.
    SliceData(Vec<u8>),
    /// Abstraction over `VAEncSequenceParameterBufferType`. Needed for MPEG2, VP8, VP9, H264, HEVC.
    EncSequenceParameter(EncSequenceParameter),
    /// Abstraction over `VAEncPictureParameterBufferType`. Needed for MPEG2, VP8, VP9, H264, HEVC.
    EncPictureParameter(EncPictureParameter),
    /// Abstraction over `VAEncSliceParameterBufferType`. Needed for MPEG2, VP8, VP9, H264, HEVC.
    EncSliceParameter(EncSliceParameter),
    /// Abstraction over `VAEncMacroblockMapBufferType`. Needed for H264.
    EncMacroblockParameterBuffer(EncMacroblockParameterBuffer),
    /// Abstraction over `VAEncCodedBufferType`. Needed for MPEG2, VP8, VP9, H264, HEVC.
    EncCodedBuffer(usize),
    /// Abstraction over `VAEncMiscParameterBuffer`.
    EncMiscParameter(EncMiscParameter),
    /// Abstraction over `VAProcPipelineParameterBuffer`.
    ProcPipelineParameter(proc_pipeline::ProcPipelineParameterBuffer),
    /// Abstraction over `VAQMatrixBufferType`.
    QMatrix(QMatrix),
    /// Abstraction over `VAEncPackedHeaderParameterBufferType`.
    EncPackedHeaderParameter(EncPackedHeaderParameter),
    /// Abstraction over `VAEncPackedHeaderDataBufferType`.
    EncPackedHeaderData(Vec<u8>),
    /// Abstraction over `VAEncryptionParameters`
    EncryptionParameters(bindings::VAEncryptionParameters),
    /// Abstraction over `VAProtectedSliceDataBufferType`.
    ProtectedSliceDataBuffer(Vec<u8>),
    /// Abstraction over `VACencStatusParameters`.
    /// The structure is defined in the intel downstream header.
    #[cfg(feature = "intel-protected-content-headers")]
    CencStatusParameterBuffer(bindings::VACencStatusParameters),
}

impl BufferType {
    /// Returns the inner FFI buffer type.
    pub(crate) fn inner(&self) -> bindings::VABufferType::Type {
        match self {
            BufferType::PictureParameter(_) => bindings::VABufferType::VAPictureParameterBufferType,
            BufferType::SliceParameter(_) => bindings::VABufferType::VASliceParameterBufferType,
            BufferType::IQMatrix(_) => bindings::VABufferType::VAIQMatrixBufferType,
            BufferType::HuffmanTable(_) => bindings::VABufferType::VAHuffmanTableBufferType,
            BufferType::Probability(_) => bindings::VABufferType::VAProbabilityBufferType,
            BufferType::SliceData { .. } => bindings::VABufferType::VASliceDataBufferType,

            BufferType::EncSequenceParameter(_) => {
                bindings::VABufferType::VAEncSequenceParameterBufferType
            }

            BufferType::EncPictureParameter(_) => {
                bindings::VABufferType::VAEncPictureParameterBufferType
            }

            BufferType::EncSliceParameter(_) => {
                bindings::VABufferType::VAEncSliceParameterBufferType
            }

            BufferType::EncMacroblockParameterBuffer(_) => {
                bindings::VABufferType::VAEncMacroblockMapBufferType
            }

            BufferType::EncCodedBuffer(_) => bindings::VABufferType::VAEncCodedBufferType,

            BufferType::EncMiscParameter(_) => bindings::VABufferType::VAEncMiscParameterBufferType,

            BufferType::ProcPipelineParameter(_) => {
                bindings::VABufferType::VAProcPipelineParameterBufferType
            }

            BufferType::QMatrix(_) => bindings::VABufferType::VAQMatrixBufferType,

            BufferType::EncPackedHeaderParameter(_) => {
                bindings::VABufferType::VAEncPackedHeaderParameterBufferType
            }

            BufferType::EncPackedHeaderData(_) => {
                bindings::VABufferType::VAEncPackedHeaderDataBufferType
            }

            BufferType::EncryptionParameters(_) => {
                bindings::VABufferType::VAEncryptionParameterBufferType
            }
            BufferType::ProtectedSliceDataBuffer(_) => {
                bindings::VABufferType::VAProtectedSliceDataBufferType
            }
            #[cfg(feature = "intel-protected-content-headers")]
            BufferType::CencStatusParameterBuffer(_) => {
                bindings::VACencStatusParameterBufferType as bindings::VABufferType::Type
            }
        }
    }
}

/// Abstraction over the `PictureParameterBuffer` types we support.
pub enum PictureParameter {
    /// Wrapper over VAPictureParameterBufferMPEG2.
    MPEG2(mpeg2::PictureParameterBufferMPEG2),
    /// Wrapper over VAPictureParameterBufferVP8.
    VP8(vp8::PictureParameterBufferVP8),
    /// Wrapper over VAPictureParameterBufferVP9.
    VP9(vp9::PictureParameterBufferVP9),
    /// Wrapper over VAPictureParameterBufferH264.
    H264(h264::PictureParameterBufferH264),
    /// Wrapper over VAPictureParameterBufferHEVC
    HEVC(hevc::PictureParameterBufferHEVC),
    /// Wrapper over VAPictureParameterBufferHEVCRext
    HEVCRext(hevc::PictureParameterBufferHEVCRext),
    /// Wrapper over VAPictureParameterBufferHEVCScc
    HEVCScc(hevc::PictureParameterBufferHEVCScc),
    /// Wrapper over VADecPictureParameterBufferAV1
    AV1(av1::PictureParameterBufferAV1),
    /// Wrapper over VAPictureParameterBufferJPEGBaseline
    JPEGBaseline(jpeg_baseline::PictureParameterBufferJPEGBaseline),
    /// Wrapper over VAEncPictureParameterBufferJPEG
    EncJPEG(enc_jpeg::EncPictureParameterBufferJPEG),
}

/// Abstraction over the `SliceParameterBuffer` types we support
pub enum SliceParameter {
    /// Wrapper over VASliceParameterBufferMPEG2
    MPEG2(mpeg2::SliceParameterBufferMPEG2),
    /// Wrapper over VASliceParameterBufferVP8
    VP8(vp8::SliceParameterBufferVP8),
    /// Wrapper over VASliceParameterBufferVP9
    VP9(vp9::SliceParameterBufferVP9),
    /// Wrapper over VASliceParameterBufferH264
    H264(h264::SliceParameterBufferH264),
    /// Wrapper over VASliceParameterBufferHEVC
    HEVC(hevc::SliceParameterBufferHEVC),
    /// Wrapper over VASliceParameterBufferHEVCRext
    HEVCRext(hevc::SliceParameterBufferHEVCRext),
    /// Wrapper over VASliceParameterBufferAV1
    AV1(av1::SliceParameterBufferAV1),
    /// Wrapper over VASliceParameterBufferJPEGBaseline
    JPEGBaseline(jpeg_baseline::SliceParameterBufferJPEGBaseline),
    /// Wrapper over VAEncSliceParameterBufferJPEG
    EncJpeg(enc_jpeg::EncSliceParameterBufferJPEG),
}

/// Abstraction over the `IQMatrixBuffer` types we support.
pub enum IQMatrix {
    /// Abstraction over `VAIQMatrixBufferMPEG2`
    MPEG2(mpeg2::IQMatrixBufferMPEG2),
    /// Abstraction over `VAIQMatrixBufferVP8`
    VP8(vp8::IQMatrixBufferVP8),
    /// Abstraction over `VAIQMatrixBufferH264`
    H264(h264::IQMatrixBufferH264),
    /// Abstraction over `VAIQMatrixBufferHEVC`
    HEVC(hevc::IQMatrixBufferHEVC),
    /// Abstraction over `VAIQMatrixBufferJPEGBaseline``
    JPEGBaseline(jpeg_baseline::IQMatrixBufferJPEGBaseline),
}

/// Abstraction over the `HuffmanTable` types we support.
pub enum HuffmanTable {
    /// Abstraction over `VAHuffmanTableBufferJPEGBaseline`
    JPEGBaseline(jpeg_baseline::HuffmanTableBufferJPEGBaseline),
}

/// Abstraction over the `QMatrix` types we support.
pub enum QMatrix {
    /// Abstraction over `VAQMatrixBufferJPEG`
    JPEG(enc_jpeg::QMatrixBufferJPEG),
}

/// Abstraction over the `EncSequenceParameter` types we support.
pub enum EncSequenceParameter {
    /// Abstraction over `VAEncSequenceParameterBufferH264`
    H264(h264::EncSequenceParameterBufferH264),
    /// Abstraction over `VAEncSequenceParameterBufferHEVC`
    HEVC(hevc::EncSequenceParameterBufferHEVC),
    /// Abstraction over `VAEncSequenceParameterBufferVP8`
    VP8(vp8::EncSequenceParameterBufferVP8),
    /// Abstraction over `VAEncSequenceParameterBufferVP9`
    VP9(vp9::EncSequenceParameterBufferVP9),
    /// Abstraction over `VAEncSequenceParameterBufferAV1`
    AV1(av1::EncSequenceParameterBufferAV1),
}

/// Abstraction over the `EncPictureParameter` types we support.
pub enum EncPictureParameter {
    /// Abstraction over `VAEncPictureParameterBufferH264`
    H264(h264::EncPictureParameterBufferH264),
    /// Abstraction over `VAEncPictureParameterBufferHEVC`
    HEVC(hevc::EncPictureParameterBufferHEVC),
    /// Abstraction over `VAEncPictureParameterBufferVP8`
    VP8(vp8::EncPictureParameterBufferVP8),
    /// Abstraction over `VAEncPictureParameterBufferVP9`
    VP9(vp9::EncPictureParameterBufferVP9),
    /// Abstraction over `VAEncPictureParameterBufferAV1`
    AV1(av1::EncPictureParameterBufferAV1),
}

/// Abstraction over the `EncSliceParameter` types we support.
pub enum EncSliceParameter {
    /// Abstraction over `VAEncSliceParameterBufferH264`
    H264(h264::EncSliceParameterBufferH264),
    /// Abstraction over `VAEncSliceParameterBufferHEVC`
    HEVC(hevc::EncSliceParameterBufferHEVC),
    /// Abstraction over `VAEncTileGroupBufferAV1`
    AV1(av1::EncTileGroupBufferAV1),
}

/// Abstraction over the `EncMacroblockParameterBuffer` types we support.
pub enum EncMacroblockParameterBuffer {
    /// Abstraction over `VAEncMacroblockParameterBufferH264`
    H264(h264::EncMacroblockParameterBufferH264),
}

/// Wrapper type representing a buffer created with `vaCreateBuffer` with VAEncCodedBufferType.
pub struct EncCodedBuffer {
    buffer: Buffer,
    size: usize,
}

impl EncCodedBuffer {
    pub(crate) fn new(context: Rc<Context>, size: usize) -> Result<Self, VaError> {
        Ok(Self { buffer: Buffer::new(context, BufferType::EncCodedBuffer(size))?, size })
    }

    /// Convenience function to return buffer's `VABufferID`.
    pub fn id(&self) -> bindings::VABufferID {
        self.buffer.id
    }

    /// Returns the size of the buffer in bytes.
    pub fn size(&self) -> usize {
        self.size
    }
}

/// Helper to access a single segment of mapped coded buffer
pub struct MappedCodedSegment<'s> {
    pub bit_offset: u32,
    pub status: u32,
    pub buf: &'s [u8],
}

/// Helper to access segments of mapped coded buffer
pub struct MappedCodedBuffer<'p> {
    segments: Vec<MappedCodedSegment<'p>>,
    buffer: &'p EncCodedBuffer,
}

impl<'p> MappedCodedBuffer<'p> {
    /// Map a 'VAEncCodedBufferType' buffer.
    pub fn new(buffer: &'p EncCodedBuffer) -> Result<Self, VaError> {
        let mut addr = std::ptr::null_mut();
        let mut segments = Vec::new();

        // SAFETY: `buffer` holds a valid `VABufferID` and `addr` is a valid out pointer.
        unsafe {
            va_check!(bindings::vaMapBuffer(
                buffer.buffer.context.display().handle(),
                buffer.id(),
                &mut addr
            ))?
        };

        while !addr.is_null() {
            // SAFETY: `addr` is non-null and points to a `VACodedBufferSegment` returned by
            // `vaMapBuffer` (or linked via `segment.next`) that stays valid while mapped.
            let segment: &bindings::VACodedBufferSegment =
                unsafe { &*(addr as *const bindings::VACodedBufferSegment) };

            let size = segment.size;
            let buf = segment.buf;

            // SAFETY: `buf` and `size` describe a valid byte slice provided by the VA-API driver
            // for the mapped coded buffer segment, which remains mapped until `Self` is dropped.
            let buf = unsafe { std::slice::from_raw_parts(buf as *mut u8, size as usize) };

            segments.push(MappedCodedSegment {
                bit_offset: segment.bit_offset,
                status: segment.status,
                buf,
            });

            addr = segment.next;
        }

        Ok(Self { segments, buffer })
    }

    /// Returns an iterator over the segments.
    ///
    /// The returned iterator and the yielded `&[u8]` slices are bound to the lifetime of `&self`
    /// to ensure they do not outlive this `MappedCodedBuffer` (which unmaps the underlying memory
    /// when dropped).
    pub fn iter<'a>(&'a self) -> impl Iterator<Item = &'a MappedCodedSegment<'a>> {
        self.segments.iter()
    }

    /// Returns the mapped coded segments.
    ///
    /// The returned reference and the underlying `&[u8]` buffers inside the segments are bound to
    /// the lifetime of `&self` to ensure they do not outlive this `MappedCodedBuffer` (which
    /// unmaps the underlying memory when dropped).
    pub fn segments<'a>(&'a self) -> &'a Vec<MappedCodedSegment<'a>> {
        &self.segments
    }
}

impl<'p> Drop for MappedCodedBuffer<'p> {
    fn drop(&mut self) {
        // SAFETY: `self.buffer` holds a valid, currently mapped `VABufferID`.
        let status = unsafe {
            va_check!(bindings::vaUnmapBuffer(
                self.buffer.buffer.context.display().handle(),
                self.buffer.id(),
            ))
        };

        if let Err(e) = status {
            error!("vaUnmapBuffer failed: {e}");
        }
    }
}

/// Abstraction over the `EncMiscParameterBuffer` types we support.
pub enum EncMiscParameter {
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterFrameRate`.
    FrameRate(EncMiscParameterFrameRate),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterRateControl`.
    RateControl(EncMiscParameterRateControl),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterMaxSliceSize`.
    MaxSliceSize(EncMiscParameterMaxSliceSize),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterBufferMaxFrameSize`.
    MaxFrameSize(EncMiscParameterBufferMaxFrameSize),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterSkipFrame`.
    SkipFrame(EncMiscParameterSkipFrame),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterHRD`.
    HRD(EncMiscParameterHRD),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterBufferQualityLevel`.
    QualityLevel(EncMiscParameterBufferQualityLevel),
    /// Wrapper over `VAEncMiscParameterBuffer` with `VAEncMiscParameterQuantization`.
    Quantization(EncMiscParameterQuantization),
}

/// Abstraction over the `VAEncPackedHeaderType` enum values we support.
#[repr(u32)]
pub enum EncPackedHeaderType {
    /// Sequence header
    Sequence = bindings::VAEncPackedHeaderType::VAEncPackedHeaderSequence,
    /// Picture header
    Picture = bindings::VAEncPackedHeaderType::VAEncPackedHeaderPicture,
    /// Slice header
    Slice = bindings::VAEncPackedHeaderType::VAEncPackedHeaderSlice,
    /// Raw data
    RawData = bindings::VAEncPackedHeaderType::VAEncPackedHeaderRawData,
}

/// Abstraction over `EncPackedHeaderParameterBuffer` types we support
pub struct EncPackedHeaderParameter(Box<bindings::VAEncPackedHeaderParameterBuffer>);

impl EncPackedHeaderParameter {
    /// Creates a new `EncPackedHeaderParameter` from the given `VAEncPackedHeaderParameterBuffer`.
    pub fn new(type_: EncPackedHeaderType, length_in_bits: u32, has_emulation: bool) -> Self {
        Self(Box::new(bindings::VAEncPackedHeaderParameterBuffer {
            type_: type_ as _,
            bit_length: length_in_bits,
            has_emulation_bytes: has_emulation as u8,
            ..Default::default()
        }))
    }

    /// Returns a mutable reference to the inner `VAEncPackedHeaderParameterBuffer`.
    pub fn inner_mut(&mut self) -> &mut bindings::VAEncPackedHeaderParameterBuffer {
        &mut self.0
    }
}
