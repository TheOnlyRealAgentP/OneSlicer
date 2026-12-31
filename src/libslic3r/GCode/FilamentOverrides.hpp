#pragma once

#include <cstddef>
#include <memory>
#include <string>
#include <vector>

namespace Slic3r {

class ConfigBase;
class ConfigOption;
class FullPrintConfig;

// Speeds and accelerations a filament sets itself instead of taking those of the print settings (its options
// "filament_print_<name of the print setting>"). The G-code writer reads the print settings from one config; this
// puts the values of the filament in use into that config, so that everything derived from them (small perimeters,
// overhang speeds in percent, ...) follows. While no filament sets one, nothing is touched.
class FilamentOverrides
{
public:
    // In front of the name of the print setting. Not "filament_" alone: Bambu Studio has filament_bridge_speed and
    // filament_overhang_1_4_speed with a switch of their own, and the filaments of Bambu printers come with values for them.
    static constexpr const char *prefix = "filament_print_";
    // The print settings that can be replaced while the paths are written. The number of walls is not among them:
    // it is decided when the regions are made (region_config_from_model_volume).
    static const std::vector<std::string>& keys();

    // Finds out which filaments set something. `config`: the settings of the filaments and those that hold for the whole print.
    // `allowed`: false for test prints, they try out speeds of their own.
    void init(const FullPrintConfig &config, bool allowed);
    // config.apply(from) with the values of the filament at `index` on top, except where `from` differs from the settings of
    // the whole print: what somebody set for one object or part counts more. npos: no filament yet.
    void apply(FullPrintConfig &config, const ConfigBase &from, bool ignore_nonexistent, size_t index);
    // Another filament is in use since the last apply().
    void set_filament(FullPrintConfig &config, size_t index);

private:
    void lay_on(FullPrintConfig &config, size_t index);
    void take_off(FullPrintConfig &config);

    struct Setting { std::string key; std::unique_ptr<ConfigOption> print; };
    std::vector<Setting> m_used;        // print settings that at least one filament replaces, with the value for the whole print
    std::vector<Setting> m_replaced;    // what is to be put back when the filament or the part changes
    size_t               m_index { size_t(-1) };
};

} // namespace Slic3r
