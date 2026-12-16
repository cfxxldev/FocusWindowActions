use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.focuswindowactions.gui")
            .qml_files(["qml/Main.qml", "qml/CommandList.qml"]),
    )
    .qt_module("Quick")
    .qt_module("Widgets")
    .files(["src/application.rs", "src/backend.rs"])
    .build();
}
