///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_PRINTSUMMARY_HPP
#define VGCODE_PRINTSUMMARY_HPP

#include "../include/PathVertex.hpp"
#include "../include/ColorPrint.hpp"
#include "ExtrusionRoles.hpp"
#include "Layers.hpp"

#include <array>
#include <cfloat>
#include <cstdint>
#include <map>
#include <vector>

namespace libvgcode {

static constexpr const AABox EMPTY_BOX = { Vec3{ FLT_MAX, FLT_MAX, FLT_MAX }, Vec3{ -FLT_MAX, -FLT_MAX, -FLT_MAX } };

//
// What follows from all the vertices of a print together. Collected once, while the vertices are added.
//
struct PrintSummary
{
    Layers layers;
    std::array<float, TIME_MODES_COUNT> total_time{ 0.0f, 0.0f };
    std::array<float, TIME_MODES_COUNT> travels_time{ 0.0f, 0.0f };
    //
    // For each layer L, the index of the first vertex whose layer_id is >= L, and the time at which it begins, summed in
    // vertex order. A layer with no vertex of its own has those of the next one.
    //
    std::vector<uint32_t> layer_first_vertex;
    std::array<std::vector<float>, TIME_MODES_COUNT> layer_start_times;
    bool layers_in_vertex_order{ true };

    std::array<bool, size_t(EOptionType::COUNT)> options{};
    ExtrusionRoles extrusion_roles;
    std::map<uint8_t, std::vector<ColorPrint>> used_extruders;
    //
    // Boxes of the positions of the vertices of each move type and, for the extrusions, of each role
    //
    std::array<AABox, size_t(EMoveType::COUNT)> type_boxes;
    std::array<AABox, size_t(EGCodeExtrusionRole::COUNT)> role_boxes;

    PrintSummary();
    void add(uint32_t id, const PathVertex& v);
    void finish(uint32_t vertices_count);

private:
    uint32_t m_last_layer_id{ 0 };
    std::array<bool, size_t(EGCodeExtrusionRole::COUNT)> m_roles_found{};
    std::array<std::array<float, TIME_MODES_COUNT>, size_t(EGCodeExtrusionRole::COUNT)> m_roles_times{};
    int m_last_extruder_id{ -1 };
    std::vector<ColorPrint>* m_last_extruder{ nullptr };
};

} // namespace libvgcode

#endif // VGCODE_PRINTSUMMARY_HPP
