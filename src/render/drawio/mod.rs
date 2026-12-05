//! The draw.io emitter.
//!
//! Three steps, one submodule each: the domain graph becomes a *scene*
//! (appearance, sizes, merged flows), the scene is placed, and the placed scene
//! is written as draw.io XML.

// Not reachable from the pipeline until the emitter is wired in.
#[allow(dead_code)]
mod layout;
#[allow(dead_code)]
mod scene;
