// What differs between the systems the core runs on: one implementation each in platform/android and platform/linux.
// Everything else in the core is the same code everywhere. Android's small system headers the core includes
// (android/log.h) have stand-ins in platform/linux/include.
#pragma once
#include <string>
#include <vector>

namespace orca { namespace platform {

// the library was loaded into the app (JNI_OnLoad)
void library_loaded();
// before the engine starts: the environment upstream's code and the plugins count on (home folder, temporary folder,
// the certificates HTTPS is checked with)
void prepare_environment(const std::string &data_dir);
// where downloads go until the user chooses another folder
std::string downloads_dir(const std::string &data_dir);

// Troubleshoot Center, Network Test
std::string os_type();      // "Android", "Linux"
std::string os_release();   // "Android 16 (API 36)", "Debian GNU/Linux 12 (bookworm)"
std::string device_name();  // the maker and model, empty when unknown

// the folders the system's fonts are in
std::vector<std::string> font_dirs();

// the EGL display (EGLDisplay) for drawing without a window; null: OpenGL ES 3 does not work here.
// Linux: CORE_GL chooses, "software" draws with the processor (tests), "hardware" takes only a graphics card, unset
// takes the graphics card when there is one that works
void *offscreen_display();

}} // namespace orca::platform
