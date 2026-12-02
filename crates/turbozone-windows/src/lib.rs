mod backend;
mod handle;
pub mod native;
pub mod window;
pub mod dpi;

pub use backend::Platform;
pub use handle::Handle;
pub use window::center_window;
pub use window::resize_window;

pub use windows::core::{
    Error  as NativeError,
    Result as NativeResult,
};
