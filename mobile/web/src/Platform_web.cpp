// What the core asks the system for (core/src/Platform.hpp), in a web page.
#include "Platform.hpp"

#include <cstdlib>

#include <EGL/egl.h>
#include <boost/filesystem.hpp>

namespace fs = boost::filesystem;

namespace orca { namespace platform {

void library_loaded() {}
void prepare_environment(const std::string &data_dir)
{
    ::setenv("HOME", data_dir.c_str(), 1);
    ::setenv("TMPDIR", (fs::path(data_dir) / "tmp").string().c_str(), 1);
}
std::string downloads_dir(const std::string &data_dir)
{
    const fs::path dir = fs::path(data_dir) / "Downloads";
    fs::create_directories(dir);
    return dir.string();
}
std::string os_type() { return "Web"; }
std::string os_release() { return "Web"; }
std::string device_name() { return ""; }
std::vector<std::string> font_dirs() { return {}; }   // only the fonts that come with the program
void *offscreen_display() { return (void *) eglGetDisplay(EGL_DEFAULT_DISPLAY); }   // a number here

}} // namespace orca::platform
