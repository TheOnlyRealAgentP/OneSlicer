#include "Platform.hpp"

#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iterator>
#include <pthread.h>
#include <unistd.h>

#include <EGL/egl.h>
#include <android/log.h>
#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>
#include <sys/system_properties.h>

namespace fs = boost::filesystem;

namespace orca { namespace platform {

// stdout/stderr -> logcat
static int g_pipe[2];
static void *log_thread(void *)
{
    char buf[1024]; std::string line; ssize_t n;
    while ((n = read(g_pipe[0], buf, sizeof buf)) > 0)
        for (ssize_t i = 0; i < n; i++) {
            if (buf[i] == '\n') { __android_log_write(ANDROID_LOG_INFO, "orcacore-out", line.c_str()); line.clear(); }
            else line += buf[i];
        }
    return nullptr;
}

void library_loaded()
{
    setvbuf(stdout, nullptr, _IOLBF, 0);
    setvbuf(stderr, nullptr, _IONBF, 0);
    if (pipe(g_pipe) == 0) {
        dup2(g_pipe[1], 1); dup2(g_pipe[1], 2);
        pthread_t t; pthread_create(&t, nullptr, log_thread, nullptr); pthread_detach(t);
    }
}

// libcurl wants one PEM bundle (the desktop's distro file); Android keeps its trust store as a directory of PEM files
// (the updatable APEX one first). Concatenated at each start; Http hands it to curl as SSL_CERT_FILE.
static void build_ca_bundle(const fs::path &out)
{
    for (const char *d : {"/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"}) {
        boost::system::error_code ec;
        if (!fs::is_directory(d, ec)) continue;
        std::string pem;
        for (fs::directory_iterator it(d, ec), end; !ec && it != end; it.increment(ec)) {
            std::ifstream in(it->path().string(), std::ios::binary);
            if (in) pem += std::string(std::istreambuf_iterator<char>(in), {}) + "\n";
        }
        if (pem.empty()) continue;
        std::ofstream(out.string(), std::ios::binary | std::ios::trunc) << pem;
        ::setenv("SSL_CERT_FILE", out.string().c_str(), 1);
        return;
    }
    BOOST_LOG_TRIVIAL(error) << "no system CA store: HTTPS with certificate checks will fail";
}

void prepare_environment(const std::string &data_dir)
{
    // Android gives the app no usable home: Python plugins expanding "~" landed in /data (Permission denied on
    // ~/Downloads, #18). Home is the data folder, which the "Orca Slicer" files root shows, so downloads can be found.
    ::setenv("HOME", data_dir.c_str(), 1);
    ::setenv("TMPDIR", (fs::path(data_dir) / "tmp").string().c_str(), 1);
    build_ca_bundle(fs::path(data_dir) / "cacert.pem");
}

std::string downloads_dir(const std::string &data_dir)
{
    const fs::path dir = fs::path(data_dir) / "Downloads";
    fs::create_directories(dir);
    return dir.string();
}

static std::string property(const char *name)
{
    char value[PROP_VALUE_MAX] = "";
    __system_property_get(name, value);
    return value;
}

std::string os_type() { return "Android"; }
std::string os_release() { return "Android " + property("ro.build.version.release") + " (API " + property("ro.build.version.sdk") + ")"; }
std::string device_name() { return property("ro.product.manufacturer") + " " + property("ro.product.model"); }

std::vector<std::string> font_dirs() { return {"/system/fonts", "/product/fonts"}; }

void *offscreen_display() { return eglGetDisplay(EGL_DEFAULT_DISPLAY); }

}} // namespace orca::platform
