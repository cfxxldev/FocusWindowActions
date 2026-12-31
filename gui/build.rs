use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.focuswindowactions.gui")
            .qml_files(["qml/Main.qml", "qml/CommandList.qml"]),
    )
    // Translations are found here by QQmlApplicationEngine.
    .qrc_resources(["qml/i18n/qml_de.qm", "qml/i18n/qml_en.qm"])
    .qt_module("Quick")
    .qt_module("Widgets")
    .files(["src/application.rs", "src/backend.rs"])
    .build();
}
