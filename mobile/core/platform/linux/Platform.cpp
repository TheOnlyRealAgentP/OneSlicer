#include <cstdio>
#include "Platform.hpp"

#include <cstdlib>
#include <cstring>
#include <fstream>
#include <set>

#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>
#include <dlfcn.h>
#include <fontconfig/fontconfig.h>
#include <unistd.h>

namespace fs = boost::filesystem;

extern "C" int Py_IsInitialized(void);

namespace orca { namespace platform {

void library_loaded() {}   // stdout and stderr stay the program's

// The OpenSSL in the core knows no system folder. Every distribution keeps its list of trusted certificates elsewhere;
// OpenSSL, curl and the plugins' Python all read these two variables. What the user set stays.
static void use_system_certificates()
{
    if (::getenv("SSL_CERT_FILE") || ::getenv("SSL_CERT_DIR")) return;
    for (const char *f : {"/etc/ssl/certs/ca-certificates.crt",                      // Debian, Ubuntu, Arch, Flatpak
                          "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",       // Fedora, RHEL
                          "/etc/ssl/ca-bundle.pem", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/cert.pem"})
        if (::access(f, R_OK) == 0) { ::setenv("SSL_CERT_FILE", f, 1); return; }
    for (const char *d : {"/etc/pki/ca-trust/extracted/pem/directory-hash", "/etc/ssl/certs"})
        if (::access(d, R_OK | X_OK) == 0) { ::setenv("SSL_CERT_DIR", d, 1); return; }
    BOOST_LOG_TRIVIAL(error) << "no system CA store: HTTPS with certificate checks will fail";
}

// A Java program loads the core with its symbols private to it, and the libraries the core needs likewise. Python's
// extension modules look their interpreter up among the global ones: without this no plugin could import them.
static void share_python()
{
    Dl_info info{};
    if (::dladdr(reinterpret_cast<void *>(&Py_IsInitialized), &info) == 0 || info.dli_fname == nullptr) return;
    if (std::strstr(info.dli_fname, "libpython") && !::dlopen(info.dli_fname, RTLD_NOW | RTLD_GLOBAL | RTLD_NOLOAD))
        BOOST_LOG_TRIVIAL(error) << "Python plugins: " << ::dlerror();
}

void prepare_environment(const std::string &)
{
    // what other libraries registered before is not taken down under running threads either: everything is written, so the
    // end is at once
    static const int once = ::on_exit([](int status, void *) { std::fflush(nullptr); ::_exit(status); }, nullptr);
    (void) once;
    // the home and the temporary folder are the user's own: they are not changed
    use_system_certificates();
    share_python();
}

// the user's own Downloads folder, under the name the desktop gave it (xdg-user-dirs)
std::string downloads_dir(const std::string &data_dir)
{
    const char *home = ::getenv("HOME"), *config = ::getenv("XDG_CONFIG_HOME");
    if (home == nullptr || *home == 0) return (fs::path(data_dir) / "Downloads").string();
    std::ifstream in((config && *config ? fs::path(config) : fs::path(home) / ".config").string() + "/user-dirs.dirs");
    for (std::string line; std::getline(in, line);)
        if (line.rfind("XDG_DOWNLOAD_DIR=\"", 0) == 0 && line.back() == '"') {
            std::string dir = line.substr(18, line.size() - 19);
            if (dir.rfind("$HOME/", 0) == 0) dir = home + dir.substr(5);
            if (!dir.empty() && dir.front() == '/') return dir;
        }
    return (fs::path(home) / "Downloads").string();
}

std::string os_type() { return "Linux"; }

std::string os_release()
{
    for (const char *path : {"/run/host/os-release", "/etc/os-release", "/usr/lib/os-release"}) {   // the first: seen from a Flatpak
        std::ifstream in(path);
        for (std::string line; std::getline(in, line);)
            if (line.rfind("PRETTY_NAME=", 0) == 0) {
                std::string name = line.substr(12);
                if (name.size() > 1 && (name.front() == '"' || name.front() == '\'') && name.back() == name.front()) name = name.substr(1, name.size() - 2);
                return name;
            }
    }
    return "Linux";
}

std::string device_name()
{
    std::string out;
    for (const char *path : {"/sys/devices/virtual/dmi/id/sys_vendor", "/sys/devices/virtual/dmi/id/product_name"}) {
        std::ifstream in(path);
        std::string   line;
        if (std::getline(in, line) && !line.empty()) out += (out.empty() ? "" : " ") + line;
    }
    return out;
}

std::vector<std::string> font_dirs()
{
    std::set<std::string> dirs;
    if (FcConfig *config = FcInitLoadConfigAndFonts()) {
        if (FcStrList *list = FcConfigGetFontDirs(config)) {   // the configured folders and all below them
            while (const FcChar8 *dir = FcStrListNext(list)) dirs.insert(reinterpret_cast<const char *>(dir));
            FcStrListDone(list);
        }
        FcConfigDestroy(config);
    }
    if (dirs.empty()) dirs.insert("/usr/share/fonts");
    return {dirs.begin(), dirs.end()};
}

}} // namespace orca::platform
