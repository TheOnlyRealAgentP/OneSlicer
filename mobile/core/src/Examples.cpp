// The guided examples and useful objects (Rust, src/examples): the question goes through, with where our files are.
#include <cadkit.h>
#include <examples.h>

#include "Core.hpp"
#include "Plater.hpp"
#include "libslic3r/TriangleMesh.hpp"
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

// A useful object with other sizes: the design tool builds it (cadkit, without a session) into a binary STL at "stl".
// {"about": {"path", "sizes", "texts"}, "stl"}
static json examples_build(const json &a)
{
    json about = a.at("about");
    about["font"] = Slic3r::resources_dir() + "/fonts/HarmonyOS_Sans_SC_Regular.ttf";
    char     *error = nullptr;
    CadPlate *plate = cad_object(about.dump().c_str(), &error);
    if (!plate) {
        const std::string said = error ? error : "";
        if (error) cad_text_free(error);
        const json e = json::parse(said, nullptr, false);
        throw CommandError(e.is_object() ? e.value("msg", std::string("These sizes don't go together.")) : std::string("These sizes don't go together."));
    }
    std::unique_ptr<CadPlate, void (*)(CadPlate *)> guard(plate, cad_plate_free);
    indexed_triangle_set all;
    for (uint32_t i = 0; i < cad_plate_parts(plate); ++i) {
        uint32_t body = 0, key = 0; int32_t same = 0; const char *name = ""; const float *c = nullptr; const uint32_t *t = nullptr; uint64_t cn = 0, tn = 0;
        cad_plate_part(plate, i, &body, &name, &c, &cn, &t, &tn, &key, &same);
        const int first = int(all.vertices.size());
        for (uint64_t k = 0; k < cn; ++k) all.vertices.emplace_back(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
        for (uint64_t k = 0; k < tn; ++k) all.indices.emplace_back(first + int(t[3 * k]), first + int(t[3 * k + 1]), first + int(t[3 * k + 2]));
    }
    if (all.indices.empty() || !Slic3r::its_write_stl_binary(a.at("stl").get<std::string>().c_str(), "", all))
        throw CommandError("The object could not be written.");
    return json::object();
}

// color changes and pauses at a height on the current plate
static json examples_marks(const json &)
{
    Plater &p = Plater::get();
    const auto &all = p.model().plates_custom_gcodes;
    const auto  it  = all.find(p.current_plate);
    return {{"changes", it == all.end() ? 0 : it->second.gcodes.size()}};
}

static Commands reg({{"examples.ask", examples_question}, {"examples.build", examples_build}, {"examples.marks", examples_marks}});

} // namespace orca
