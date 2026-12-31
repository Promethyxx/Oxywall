//! What depends on the system the app runs on.

#[cfg(target_os = "android")]
pub mod android;
#[cfg(not(target_os = "android"))]
mod desktop;

#[cfg(not(target_os = "android"))]
pub use desktop::{keys, rotation, scheduler, wallpaper};
