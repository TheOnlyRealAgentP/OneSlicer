// Many threads at once in the engine's file system: the engine writes presets, settings and print files from several, and an order of locks that
// lets two of them wait for each other stops the page for ever. usage: files.sh
#include <atomic>
#include <chrono>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <random>
#include <string>
#include <thread>
#include <unistd.h>
#include <vector>
namespace fs = std::filesystem;
int main()
{
    const char *dirs[] = {"/data", "/data/system", "/data/user/default", "/out", "/out/a/b/c"};
    for (auto d : dirs) fs::create_directories(d);
    std::atomic<long> done{0}, wrong{0};
    std::atomic<bool> stop{false};
    std::vector<std::thread> all;
    for (int t = 0; t < 8; ++t)
        all.emplace_back([&, t] {
            std::mt19937 r(t + 1);
            while (!stop) {
                const std::string d = dirs[r() % 5], own = d + "/t" + std::to_string(t), shared = d + "/s" + std::to_string(r() % 4);
                const std::string text(r() % 5000 + 1, char('a' + t));
                { std::ofstream f(own + ".tmp", std::ios::binary); f << text; }
                std::error_code e;
                fs::rename(own + ".tmp", own, e);
                if (e) ++wrong;
                { std::ifstream f(own, std::ios::binary); std::string back((std::istreambuf_iterator<char>(f)), {}); if (back != text) ++wrong; }
                { std::ofstream f(shared + "." + std::to_string(t), std::ios::app); f << 'x'; }
                rename((shared + "." + std::to_string(t)).c_str(), shared.c_str());   // over what another thread put there
                (void) fs::exists(shared, e);
                for (auto &x : fs::directory_iterator(d, e)) { (void) x.path(); if (r() % 4 == 0) break; }
                if (r() % 8 == 0) { const std::string n = own + "dir/x/y"; fs::create_directories(n, e); fs::rename(own + "dir", d + "/moved" + std::to_string(t), e); fs::remove_all(d + "/moved" + std::to_string(t), e); fs::remove_all(own + "dir", e); }
                char cwd[200]; (void) getcwd(cwd, sizeof cwd);
                ++done;
            }
        });
    long last = -1;
    for (int s = 0; s < 10; ++s) {
        std::this_thread::sleep_for(std::chrono::seconds(1));
        if (done == last) { printf("STUCK after %ld rounds\n", last); fflush(stdout); _exit(2); }
        last = done;
    }
    stop = true;
    for (auto &t : all) t.join();
    printf("%ld rounds, %ld wrong\n", long(done), long(wrong));
    fflush(stdout);
    _exit(wrong ? 1 : 0);
}
