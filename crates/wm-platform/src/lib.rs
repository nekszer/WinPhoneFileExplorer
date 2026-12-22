#[cfg(target_os = "android")]
pub mod android;
pub mod archives;
pub mod thumbnails;
#[cfg(not(target_os = "android"))]
pub mod windows;

#[cfg(target_os = "android")]
pub use android::{set_hidden_attribute, system_accent_color, AndroidFs as PlatformFs};
#[cfg(not(target_os = "android"))]
pub use windows::{set_hidden_attribute, system_accent_color, WindowsFs as PlatformFs};
