//! QApplication, which cxx-qt-lib does not offer.

use std::{env, pin::Pin};

use cxx::UniquePtr;

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("focuswindowactions-gui/cpp/application.h");
        type QApplication;

        include!("cxx-qt-lib/qguiapplication.h");
        type QGuiApplication = cxx_qt_lib::QGuiApplication;

        #[rust_name = "new_application"]
        fn newApplication(args: &Vec<String>) -> UniquePtr<QApplication>;

        #[rust_name = "as_gui_application"]
        fn asGuiApplication(application: Pin<&mut QApplication>) -> Pin<&mut QGuiApplication>;
    }
}

pub use ffi::QApplication;

/// Creates the application with the command line arguments of this process.
pub fn new() -> UniquePtr<QApplication> {
    let args = env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    ffi::new_application(&args)
}

/// The application as its base class, for the methods that cxx-qt-lib offers.
pub fn as_gui(application: Pin<&mut QApplication>) -> Pin<&mut cxx_qt_lib::QGuiApplication> {
    ffi::as_gui_application(application)
}
