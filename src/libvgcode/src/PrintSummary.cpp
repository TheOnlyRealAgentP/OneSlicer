///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "PrintSummary.hpp"

#include <algorithm>
#include <limits>

namespace libvgcode {

static constexpr const uint32_t NONE = std::numeric_limits<uint32_t>::max();

static void extend_box(AABox& box, const Vec3& position)
{
    for (int j = 0; j < 3; ++j) {
        box[0][j] = std::min(box[0][j], position[j]);
        box[1][j] = std::max(box[1][j], position[j]);
    }
}

PrintSummary::PrintSummary()
{
    type_boxes.fill(EMPTY_BOX);
    role_boxes.fill(EMPTY_BOX);
}

void PrintSummary::add(uint32_t id, const PathVertex& v)
{
    layers.update(v, id);

    if (v.layer_id >= layer_first_vertex.size()) {
        layer_first_vertex.resize(static_cast<size_t>(v.layer_id) + 1, NONE);
        for (std::vector<float>& times : layer_start_times)
            times.resize(layer_first_vertex.size(), 0.0f);
    }
    if (layer_first_vertex[v.layer_id] == NONE) {
        layer_first_vertex[v.layer_id] = id;
        for (size_t j = 0; j < TIME_MODES_COUNT; ++j)
            layer_start_times[j][v.layer_id] = total_time[j];
    }
    layers_in_vertex_order &= v.layer_id >= m_last_layer_id;
    m_last_layer_id = v.layer_id;

    for (size_t j = 0; j < TIME_MODES_COUNT; ++j) {
        total_time[j] += v.times[j];
        if (v.type == EMoveType::Travel)
            travels_time[j] += v.times[j];
    }

    const EOptionType option_type = move_type_to_option(v.type);
    if (option_type != EOptionType::COUNT)
        options[size_t(option_type)] = true;

    if (v.type < EMoveType::COUNT)
        extend_box(type_boxes[size_t(v.type)], v.position);

    if (v.type == EMoveType::Extrude) {
        if (v.role < EGCodeExtrusionRole::COUNT) {
            const size_t role = size_t(v.role);
            m_roles_found[role] = true;
            for (size_t j = 0; j < TIME_MODES_COUNT; ++j)
                m_roles_times[role][j] += v.times[j];
            extend_box(role_boxes[role], v.position);
        }
        else
            extrusion_roles.add(v.role, v.times);

        if (m_last_extruder_id != v.extruder_id) {
            m_last_extruder_id = v.extruder_id;
            m_last_extruder = &used_extruders[v.extruder_id];
        }
        if (m_last_extruder->empty() || m_last_extruder->back().color_id != v.color_id)
            m_last_extruder->push_back({ v.extruder_id, v.color_id, v.layer_id, total_time });
    }
}

void PrintSummary::finish(uint32_t vertices_count)
{
    for (size_t role = 0; role < m_roles_found.size(); ++role) {
        if (m_roles_found[role])
            extrusion_roles.add(static_cast<EGCodeExtrusionRole>(role), m_roles_times[role]);
    }

    // back to front, so that a layer with no vertex of its own gets those of the next one and the indices never decrease
    uint32_t first_vertex = vertices_count;
    std::array<float, TIME_MODES_COUNT> start_time = total_time;
    for (size_t i = layer_first_vertex.size(); i > 0; --i) {
        if (layer_first_vertex[i - 1] < first_vertex) {
            first_vertex = layer_first_vertex[i - 1];
            for (size_t j = 0; j < TIME_MODES_COUNT; ++j)
                start_time[j] = layer_start_times[j][i - 1];
        }
        else {
            layer_first_vertex[i - 1] = first_vertex;
            for (size_t j = 0; j < TIME_MODES_COUNT; ++j)
                layer_start_times[j][i - 1] = start_time[j];
        }
    }

    if (!layers.empty())
        layers.set_view_range(0, static_cast<uint32_t>(layers.count()) - 1);
}

} // namespace libvgcode
