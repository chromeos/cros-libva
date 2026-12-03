// Copyright 2022 The ChromiumOS Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! This module implements the bindgen C FFI bindings for use within this crate

#![allow(
    missing_docs,
    non_upper_case_globals,
    non_snake_case,
    non_camel_case_types,
    dead_code,
    unsafe_op_in_unsafe_fn,
    clippy::all,
    clippy::undocumented_unsafe_blocks,
    reason = "Auto-generated FFI bindings from libva C headers via bindgen"
)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
