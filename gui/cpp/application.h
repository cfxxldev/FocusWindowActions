#pragma once

#include <memory>
#include <string>
#include <vector>

#include <QtGui/QGuiApplication>
#include <QtWidgets/QApplication>

#include "rust/cxx.h"

// A QApplication, not only a QGuiApplication, lets the platform theme choose the style that looks
// like the desktop's widgets (org.kde.desktop on Plasma).
inline std::unique_ptr<QApplication>
newApplication(const rust::Vec<rust::String>& args)
{
  // QApplication keeps references to argc and argv, so they must outlive it.
  static std::vector<std::string> strings;
  static std::vector<char*> argv;
  static int argc;
  for (const auto& arg : args) {
    strings.emplace_back(arg);
  }
  for (auto& string : strings) {
    argv.push_back(string.data());
  }
  argv.push_back(nullptr);
  argc = static_cast<int>(strings.size());
  return std::make_unique<QApplication>(argc, argv.data());
}

inline QGuiApplication&
asGuiApplication(QApplication& application)
{
  return application;
}
