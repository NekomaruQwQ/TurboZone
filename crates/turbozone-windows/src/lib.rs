mod handle;
mod platform;
pub mod native;
pub mod window;
pub mod dpi;

pub use handle::Handle;
pub use platform::PlatformImpl;
pub use window::center_window;
pub use window::resize_window;

pub use windows::core::{
    Error  as PlatformError,
    Result as PlatformResult,
};
