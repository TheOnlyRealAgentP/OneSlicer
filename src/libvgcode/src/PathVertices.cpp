///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "../include/PathVertices.hpp"

#include "../../toolpaths/include/toolpaths.h"

#include <algorithm>
#include <cassert>
#include <cstring>
#include <stdexcept>

namespace libvgcode {

static uint32_t bits(float value) { uint32_t ret; std::memcpy(&ret, &value, sizeof(ret)); return ret; }
static float number(uint32_t value) { float ret; std::memcpy(&ret, &value, sizeof(ret)); return ret; }

static void check(bool ok)
{
    if (!ok)
        throw std::runtime_error("LibVGCode: the toolpaths could not be stored or read.");
}

void PathVertices::push_back(const PathVertex& v)
{
    if (m_store == nullptr) {
        static constexpr const uint32_t NOT_FLOATS = 1u << Look | 1u << GCodeId | 1u << LayerId;
        m_store = std::shared_ptr<toolpaths_store>(toolpaths_new(ColumnsCount, ((1u << ColumnsCount) - 1) & ~NOT_FLOATS), toolpaths_free);
        check(m_store != nullptr);
        m_waiting.reserve(BLOCK);
    }

#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    if (m_size > 0 && v.type == EMoveType::Extrude && v.role != EGCodeExtrusionRole::Skirt && v.role != EGCodeExtrusionRole::SupportMaterial &&
        v.role != EGCodeExtrusionRole::SupportMaterialInterface && v.role != EGCodeExtrusionRole::WipeTower && v.role != EGCodeExtrusionRole::Custom &&
        v.role != EGCodeExtrusionRole::Brim && v.role != EGCodeExtrusionRole::SupportTransition) {
        m_cog.mass += v.weight;
        for (size_t i = 0; i < 3; ++i)
            m_cog.moment[i] += 0.5 * v.weight * (static_cast<double>(v.position[i]) + m_last_position[i]);
    }
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    m_last_position = v.position;

    const uint32_t look = static_cast<uint32_t>(v.role) | static_cast<uint32_t>(v.type) << 8 | static_cast<uint32_t>(v.extruder_id) << 16 |
        static_cast<uint32_t>(v.color_id) << 24;
    m_waiting.push_back({ bits(v.position[0]), bits(v.position[1]), bits(v.position[2]), bits(v.height), bits(v.width), bits(v.feedrate),
        bits(v.actual_feedrate), bits(v.mm3_per_mm), bits(v.fan_speed), bits(v.temperature), look, v.gcode_id, v.layer_id, bits(v.times[0]),
        bits(v.times[1]), bits(v.pressure_advance), bits(v.acceleration), bits(v.jerk) });
    ++m_size;
    if (m_waiting.size() == BLOCK)
        push_waiting();
}

void PathVertices::push_waiting()
{
    static_assert(sizeof(Row) == ColumnsCount * sizeof(uint32_t));
    if (!m_waiting.empty())
        check(toolpaths_push(m_store.get(), m_waiting.front().data(), m_waiting.size()));
    m_waiting.clear();
}

void PathVertices::finish()
{
    if (m_store == nullptr)
        return;
    push_waiting();
    std::vector<Row>().swap(m_waiting);
    check(toolpaths_finish(m_store.get()));
    assert(toolpaths_len(m_store.get()) == m_size);
}

size_t PathVertices::size_in_bytes_cpu() const
{
    return (m_store == nullptr ? 0 : toolpaths_bytes(m_store.get())) + m_cache.capacity() * sizeof(PathVertex);
}

void PathVertices::read_column(Column column, size_t first, size_t count, uint32_t* out) const
{
    if (count > 0)
        check(toolpaths_read_column(m_store.get(), column, first, count, out));
}

void PathVertices::read(size_t first, size_t count, std::vector<PathVertex>& out) const
{
    std::array<Row, BLOCK> rows;
    assert(count <= BLOCK);
    if (count > 0) {
        // the store asks for initialized memory
        std::memset(rows.data(), 0, count * sizeof(Row));
        check(toolpaths_read(m_store.get(), first, count, rows.front().data()));
    }
    out.resize(count);
    for (size_t i = 0; i < count; ++i) {
        const Row& r = rows[i];
        PathVertex& v = out[i];
        v.position         = { number(r[X]), number(r[Y]), number(r[Z]) };
        v.height           = number(r[Height]);
        v.width            = number(r[Width]);
        v.feedrate         = number(r[Feedrate]);
        v.actual_feedrate  = number(r[ActualFeedrate]);
        v.mm3_per_mm       = number(r[Mm3PerMm]);
        v.fan_speed        = number(r[FanSpeed]);
        v.temperature      = number(r[Temperature]);
        v.role             = look_role(r[Look]);
        v.type             = look_type(r[Look]);
        v.extruder_id      = static_cast<uint8_t>(r[Look] >> 16);
        v.color_id         = static_cast<uint8_t>(r[Look] >> 24);
        v.gcode_id         = r[GCodeId];
        v.layer_id         = r[LayerId];
        v.times            = { number(r[Time0]), number(r[Time1]) };
        v.pressure_advance = number(r[PressureAdvance]);
        v.acceleration     = number(r[Acceleration]);
        v.jerk             = number(r[Jerk]);
    }
}

void PathVertices::load_block(size_t block) const
{
    const size_t first = block * BLOCK;
    m_cache.clear();
    if (first >= m_size)
        throw std::out_of_range("LibVGCode: there is no such vertex.");
    read(first, std::min(BLOCK, m_size - first), m_cache);
    m_cached_block = block;
}

ShownVertices::ShownVertices(const PathVertices& vertices, const Rules& rules, const std::vector<unsigned long long>& valid_lines)
: m_store(vertices.m_store)
{
    if (m_store == nullptr)
        return;
    m_marks = std::shared_ptr<toolpaths_marks>(toolpaths_mark(m_store.get(), PathVertices::Look, rules.data(), valid_lines.data(), valid_lines.size()),
        toolpaths_marks_free);
    check(m_marks != nullptr);
}

std::pair<const uint32_t*, size_t> ShownVertices::ids(EKind kind) const
{
    size_t count = 0;
    const uint32_t* ids = m_marks == nullptr ? nullptr : toolpaths_marks_list(m_marks.get(), static_cast<uint32_t>(kind), &count);
    return { ids, count };
}

void ShownVertices::drop_ids()
{
    if (m_marks != nullptr)
        toolpaths_marks_drop_lists(m_marks.get());
}

size_t ShownVertices::count_before(EKind kind, size_t id) const
{
    if (m_marks == nullptr)
        return 0;
    const size_t ret = toolpaths_marks_before(m_marks.get(), m_store.get(), static_cast<uint32_t>(kind), id);
    check(ret != SIZE_MAX);
    return ret;
}

} // namespace libvgcode
