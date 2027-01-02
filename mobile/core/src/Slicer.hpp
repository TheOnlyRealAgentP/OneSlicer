// Slicing: one Print per plate, processed on a worker thread (desktop BackgroundSlicingProcess + the CLI's per plate
// loop in OrcaSlicer.cpp), results kept for the preview and for export.
#pragma once
#include <atomic>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "PreviewData.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libslic3r/Print.hpp"

namespace orca {

struct PlateSlice
{
    std::unique_ptr<Slic3r::Print>  print;
    Slic3r::GCodeProcessorResult    result;       // without its moves, which are in preview
    std::shared_ptr<const PreviewData> preview;
    std::string                     gcode_path;   // temporary file of the last export
    bool                            valid{false};
    unsigned                        result_id{0};
    size_t                          settings{0};  // Core::settings_mark of what it was made with
    unsigned                        layers{0};    // the moves go to the preview, so their number is kept here
    nlohmann::json                  check;        // what FileCheck found in it
    bool                            allowed{false};   // the person wants it although something is wrong
};

class Slicer
{
public:
    static Slicer &get();
    // start slicing plates (-1: all); returns false when a slice is already running
    bool start(int plate);
    // the plate with another preset and other values, for "Compare"; false when something is being sliced
    bool compare(int plate, const std::string &preset, const nlohmann::json &values, const nlohmann::json &drop, const nlohmann::json &mark);
    void cancel();
    bool running() const { return m_running; }
    PlateSlice *slice(int plate);
    // the plate's slice if it stands for the plate and the settings as they are now, otherwise nullptr. Everything that sends or
    // saves a print file asks here: a file made before the last change must not reach a printer.
    PlateSlice *current(int plate);
    // another project begins: what was sliced for the one before stands for none of its plates
    void forget();
    std::mutex result_mutex;   // guards PlateSlice::result against the preview

private:
    void run(std::vector<int> plates);
    void run_compare(int plate, std::string preset, nlohmann::json values, nlohmann::json drop, nlohmann::json mark);
    void start_over(PlateSlice &ps);
    // the program ends: a thread that is still held here would abort it (std::thread), also one that is long done
    ~Slicer() { if (m_thread.joinable()) m_thread.detach(); }
    std::mutex        m_slices_mutex;   // for the list itself; an entry stays where it is as long as the program runs
    std::vector<std::unique_ptr<PlateSlice>> m_slices;
    std::thread       m_thread;
    std::atomic<bool> m_running{false};
    std::atomic<bool> m_cancel{false};
    Slic3r::Print    *m_current{nullptr};
};

// Preferences "Auto slice after changes": a slice of the current plate after a settings change while the preview shows
void schedule_auto_reslice_if_needed();

} // namespace orca
