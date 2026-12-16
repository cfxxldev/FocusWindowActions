mod application;
mod backend;

use cxx_qt_lib::{QQmlApplicationEngine, QString, QUrl};

fn main() {
    let mut app = application::new();
    if let Some(app) = app.as_mut() {
        let mut app = application::as_gui(app);
        app.as_mut()
            .set_application_name(&QString::from("focuswindowactions-gui"));
        app.as_mut()
            .set_application_display_name(&QString::from("Focus Window Actions"));
        app.set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    }

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/org/focuswindowactions/gui/qml/Main.qml",
        ));
    }

    if let Some(app) = app.as_mut() {
        application::as_gui(app).exec();
    }
    // The engine is dropped before the application, which stops the focus log (see Backend).
}
