///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "../include/PathVertices.hpp"

#include "PrintSummary.hpp"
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

void PathVertices::swap(PathVertices& other) noexcept
{
    m_store.swap(other.m_store);
    m_summary.swap(other.m_summary);
    std::swap(m_size, other.m_size);
    std::swap(m_cog, other.m_cog);
    std::swap(m_finished, other.m_finished);
    m_waiting.swap(other.m_waiting);
    std::swap(m_last_position, other.m_last_position);
    m_cache.swap(other.m_cache);
    std::swap(m_cached_block, other.m_cached_block);
}

void PathVertices::push_back(const PathVertex& v)
{
    assert(!m_finished);
    if (m_store == nullptr) {
        static constexpr const uint32_t NOT_FLOATS = 1u << Look | 1u << GCodeId | 1u << LayerId;
        m_store = std::shared_ptr<toolpaths_store>(toolpaths_new(ColumnsCount, ((1u << ColumnsCount) - 1) & ~NOT_FLOATS), toolpaths_free);
        check(m_store != nullptr);
        m_waiting.reserve(BLOCK);
        m_summary = std::make_shared<PrintSummary>();
    }
    m_summary->add(static_cast<uint32_t>(m_size), v);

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
    if (m_store == nullptr || m_finished)
        return;
    m_finished = true;
    push_waiting();
    std::vector<Row>().swap(m_waiting);
    check(toolpaths_finish(m_store.get()));
    assert(toolpaths_len(m_store.get()) == m_size);
    m_summary->finish(static_cast<uint32_t>(m_size));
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

void PathVertices::read(size_t first, size_t count, uint32_t columns, PathVertex* out) const
{
    assert(count <= BLOCK);
    // the store asks for initialized memory
    std::array<uint32_t, BLOCK> values{};
    auto fill = [&](Column column, auto set) {
        if ((columns & 1u << column) == 0)
            return;
        read_column(column, first, count, values.data());
        for (size_t i = 0; i < count; ++i)
            set(out[i], values[i]);
    };
    fill(X, [](PathVertex& v, uint32_t value) { v.position[0] = number(value); });
    fill(Y, [](PathVertex& v, uint32_t value) { v.position[1] = number(value); });
    fill(Z, [](PathVertex& v, uint32_t value) { v.position[2] = number(value); });
    fill(Height, [](PathVertex& v, uint32_t value) { v.height = number(value); });
    fill(Width, [](PathVertex& v, uint32_t value) { v.width = number(value); });
    fill(Feedrate, [](PathVertex& v, uint32_t value) { v.feedrate = number(value); });
    fill(ActualFeedrate, [](PathVertex& v, uint32_t value) { v.actual_feedrate = number(value); });
    fill(Mm3PerMm, [](PathVertex& v, uint32_t value) { v.mm3_per_mm = number(value); });
    fill(FanSpeed, [](PathVertex& v, uint32_t value) { v.fan_speed = number(value); });
    fill(Temperature, [](PathVertex& v, uint32_t value) { v.temperature = number(value); });
    fill(Look, [](PathVertex& v, uint32_t value) {
        v.role = look_role(value);
        v.type = look_type(value);
        v.extruder_id = static_cast<uint8_t>(value >> 16);
        v.color_id = static_cast<uint8_t>(value >> 24);
    });
    fill(GCodeId, [](PathVertex& v, uint32_t value) { v.gcode_id = value; });
    fill(LayerId, [](PathVertex& v, uint32_t value) { v.layer_id = value; });
    fill(Time0, [](PathVertex& v, uint32_t value) { v.times[0] = number(value); });
    fill(Time1, [](PathVertex& v, uint32_t value) { v.times[1] = number(value); });
    fill(PressureAdvance, [](PathVertex& v, uint32_t value) { v.pressure_advance = number(value); });
    fill(Acceleration, [](PathVertex& v, uint32_t value) { v.acceleration = number(value); });
    fill(Jerk, [](PathVertex& v, uint32_t value) { v.jerk = number(value); });
}

void PathVertices::load_block(size_t block) const
{
    const size_t first = block * BLOCK;
    m_cache.clear();
    if (first >= m_size)
        throw std::out_of_range("LibVGCode: there is no such vertex.");
    m_cache.resize(std::min(BLOCK, m_size - first));
    read(first, m_cache.size(), ALL_COLUMNS, m_cache.data());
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
