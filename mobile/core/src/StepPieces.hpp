// A large STEP file in pieces: several are read at the same time, and only those are in memory.
#pragma once
#include <chrono>
#include <functional>
#include <optional>
#include <string>

#include "libslic3r/Model.hpp"

namespace orca {

// As Model::read_from_step makes it: one object with a part for each body, or for each product when its bodies stay together. Nothing when the file has to be
// read as a whole: it is small, it can't be split, or anything about a piece is not as expected. Throws a sentence when memory would not do.
// `go_on`: told how many pieces are done; false stops it, then the model is empty. From the thread that calls.
std::optional<Slic3r::Model> read_step_in_pieces(const std::string &path, double linear_deflection, double angle_deflection, bool split_compound,
                                                 const std::function<bool(int done, int of)> &go_on = {});

// Somebody pressed Cancel: there is nothing to say.
struct StepStopped {};

// For one file, from the thread that loads it. go_on() tells the screens how far it is (-1: nobody knows), with a button to stop, and says whether to go on.
struct StepWork
{
    explicit StepWork(const std::string &name);
    bool go_on(int percent) const;
    void stop_if_asked() const;      // throws StepStopped
    void is_read() const;            // from here on it can't be stopped: the button goes. Throws StepStopped when it was pressed before.
private:
    std::string                           m_name;
    std::chrono::steady_clock::time_point m_begun;
    mutable int                           m_told{-2};
};

// Throws a sentence when the whole file would need more memory than is free: a tablet ends the program then, without a word.
void step_as_a_whole_has_room(const std::string &path);

// so large that pieces are worth it
bool step_is_large(const std::string &path);

// that, or the whole file
Slic3r::Model read_step(const std::string &path, Slic3r::LoadStrategy strategy, double linear_deflection, double angle_deflection, bool split_compound);

} // namespace orca
