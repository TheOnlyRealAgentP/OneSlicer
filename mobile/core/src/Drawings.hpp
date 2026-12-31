// Work on a drawing that can take long: it shows what is going on, with a Cancel button, and stops when that is pressed (svg.cancel).
#pragma once
#include <atomic>
#include <chrono>
#include <memory>

namespace orca {

// While one of these is there, the steps of the work in this thread report and can be stopped (LargeDrawing::go_on). Short work shows nothing.
class DrawingWork
{
public:
    DrawingWork();
    ~DrawingWork();
    DrawingWork(const DrawingWork &) = delete;
    DrawingWork &operator=(const DrawingWork &) = delete;
    static bool stopped();
    static std::shared_ptr<std::atomic<bool>> flag();   // true: stopped; for jobs that look at a flag
    bool go_on(bool show_now = false);                  // tells what is going on; false: stopped
    void step(bool show_now = false);                   // the same, throws LargeDrawing::Stopped
    static DrawingWork *now();

private:
    std::chrono::steady_clock::time_point m_begun, m_told;
    bool         m_shown{false};
    DrawingWork *m_outer;
};

} // namespace orca
