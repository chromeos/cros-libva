// Copyright 2022 The ChromiumOS Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::bindings;

/// A wrapper over `VAGenericValue` giving us safe access to the underlying union members.
#[derive(Debug)]
pub enum GenericValue {
    /// A wrapper over VAGenericValueTypeInteger
    Integer(i32),
    /// A wrapper over VAGenericValueTypeFloat
    Float(f32),
    /// A wrapper over VAGenericValueTypePointer
    Pointer(*mut std::os::raw::c_void),
    /// A wrapper over VAGenericValueTypeFunc
    Func(bindings::VAGenericFunc),
}

#[derive(Debug)]
pub enum GenericValueError {
    UnexpectedType(u32),
}

impl std::fmt::Display for GenericValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenericValueError::UnexpectedType(type_) => {
                write!(f, "unexpected generic value type: {}", type_)
            }
        }
    }
}

impl std::error::Error for GenericValueError {}

impl TryFrom<bindings::VAGenericValue> for GenericValue {
    type Error = GenericValueError;

    fn try_from(value: bindings::VAGenericValue) -> Result<Self, Self::Error> {
        match value.type_ {
            bindings::VAGenericValueType::VAGenericValueTypeInteger => {
                // SAFETY: `value.type_` was checked to be `VAGenericValueTypeInteger`.
                Ok(Self::Integer(unsafe { value.value.i }))
            }
            bindings::VAGenericValueType::VAGenericValueTypeFloat => {
                // SAFETY: `value.type_` was checked to be `VAGenericValueTypeFloat`.
                Ok(Self::Float(unsafe { value.value.f }))
            }
            bindings::VAGenericValueType::VAGenericValueTypePointer => {
                // SAFETY: `value.type_` was checked to be `VAGenericValueTypePointer`.
                Ok(Self::Pointer(unsafe { value.value.p }))
            }
            bindings::VAGenericValueType::VAGenericValueTypeFunc => {
                // SAFETY: `value.type_` was checked to be `VAGenericValueTypeFunc`.
                Ok(Self::Func(unsafe { value.value.fn_ }))
            }
            _ => Err(GenericValueError::UnexpectedType(value.type_)),
        }
    }
}
