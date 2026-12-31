// The guided examples and useful objects (Rust, src/examples): the question goes through, with where our files are.
#include <examples.h>

#include "Core.hpp"
#include "Plater.hpp"
#include "libslic3r/Utils.hpp"

namespace orca {

static json examples_question(const json &a)
{
    json q = a;
    q["resources"] = Slic3r::resources_dir();
    char *answer = examples_ask(q.dump().c_str());
    json out = answer ? json::parse(answer, nullptr, false) : json();
    examples_free(answer);
    if (!out.is_object() || out.contains("error")) throw CommandError(out.value("error", std::string("failed")));
    return out;
}

// color changes and pauses at a height on the current plate
static json examples_marks(const json &)
{
    Plater &p = Plater::get();
    const auto &all = p.model().plates_custom_gcodes;
    const auto  it  = all.find(p.current_plate);
    return {{"changes", it == all.end() ? 0 : it->second.gcodes.size()}};
}

static Commands reg({{"examples.ask", examples_question}, {"examples.marks", examples_marks}});

} // namespace orca
