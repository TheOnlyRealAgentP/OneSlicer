///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "LightPicture.hpp"

#ifdef ENABLE_OPENGL_ES

#include "OpenGLUtils.hpp"
#include "Parallel.hpp"

#include "toolpaths.h"

#include <algorithm>
#include <vector>

namespace libvgcode {

static_assert(sizeof(toolpaths_corner) == LightPicture::PLACE_SIZE);

void LightPicture::reset()
{
    for (unsigned int& id : m_vao_ids) {
        if (id != 0)
            glsafe(glDeleteVertexArrays(1, &id));
        id = 0;
    }
    for (auto* ids : { &m_places_ids, &m_colors_ids }) {
        for (unsigned int& id : *ids) {
            if (id != 0)
                glsafe(glDeleteBuffers(1, &id));
            id = 0;
        }
    }
    m_counts = { 0, 0, 0 };
    m_ribbons.reset();
}

size_t LightPicture::corners_count() const
{
    return m_counts[0] + m_counts[1] + m_counts[2];
}

static constexpr const uint32_t COLUMNS[7] = { PathVertices::X, PathVertices::Y, PathVertices::Z, PathVertices::Height, PathVertices::Width, PathVertices::Look, PathVertices::LayerId };

std::vector<uint64_t> LightPicture::find_seen(const PathVertices& vertices, const Rules& rules)
{
    std::vector<uint64_t> ret((vertices.size() + 63) / 64, 0);
    if (!vertices.empty())
        toolpaths_seen(vertices.m_store.get(), COLUMNS, rules.data(), ret.data(), ret.size());
    return ret;
}

void LightPicture::make(const PathVertices& vertices, const Rules& rules, const std::vector<uint64_t>& seen, const AABox& box, float thin, size_t layers_count, uint32_t columns, const Colors& colors)
{
    reset();
    if (vertices.empty())
        return;

    toolpaths_light_wanted wanted{};
    std::copy(std::begin(COLUMNS), std::end(COLUMNS), wanted.columns);
    wanted.kinds = rules.data();
    wanted.seen = seen.data();
    wanted.seen_words = seen.size();
    wanted.tolerance = TOLERANCE_MM;
    wanted.thin = thin;
    wanted.merge = 1;
    wanted.layers = static_cast<uint32_t>(layers_count);
    m_low = { box[0][0] - 1.0f, box[0][1] - 1.0f, box[0][2] - 1.0f };
    m_step = std::max({ box[1][0] - m_low[0], box[1][1] - m_low[1], box[1][2] - m_low[2], 1.0f }) / 65535.0f;
    std::copy(m_low.begin(), m_low.end(), wanted.low);
    wanted.step = m_step;
    static constexpr const size_t PART = 64 * PathVertices::BLOCK;
    std::vector<toolpaths_ribbons*> parts((vertices.size() + PART - 1) / PART, nullptr);
    for_each_part(vertices.size(), PART, [&](size_t first, size_t last) {
        toolpaths_ribbons* ribbons = toolpaths_light(vertices.m_store.get(), &wanted, first, last);
        parts[first / PART] = ribbons;
        if (ribbons == nullptr)
            return;
        // the corners come in the order of the print: one walk through the vertices gives the colors for all three lists
        std::array<uint32_t*, ListsCount> next{};
        std::array<uint32_t*, ListsCount> end{};
        size_t to = first;
        for (uint32_t list = 0; list < ListsCount; ++list) {
            size_t count = 0;
            toolpaths_light_corners(ribbons, list, &next[list], &count);
            end[list] = next[list] + count;
            if (count > 0)
                to = std::max<size_t>(to, end[list][-1] + 1);
        }
        vertices.for_each(first, std::min(to, vertices.size()), columns, [&](size_t id, const PathVertex& v) {
            for (uint32_t list = 0; list < ListsCount; ++list) {
                if (next[list] == end[list] || *next[list] != id)
                    continue;
                const uint32_t color = colors(v);
                for (; next[list] != end[list] && *next[list] == id; ++next[list])
                    *next[list] = color;
            }
        });
    });
    m_ribbons = std::shared_ptr<toolpaths_ribbons>(toolpaths_light_join(parts.data(), parts.size()), toolpaths_light_free);
    if (m_ribbons == nullptr)
        return;

    int curr_vertex_array = 0;
    glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
    int curr_array_buffer = 0;
    glsafe(glGetIntegerv(GL_ARRAY_BUFFER_BINDING, &curr_array_buffer));
    for (uint32_t list = 0; list < ListsCount; ++list) {
        uint32_t* corner_colors = nullptr;
        const toolpaths_corner* corners = toolpaths_light_corners(m_ribbons.get(), list, &corner_colors, &m_counts[list]);
        if (m_counts[list] == 0)
            continue;
        glsafe(glGenVertexArrays(1, &m_vao_ids[list]));
        glsafe(glBindVertexArray(m_vao_ids[list]));
        auto buffer = [this, list](unsigned int& id, size_t size, const void* data) {
            glsafe(glGenBuffers(1, &id));
            glsafe(glBindBuffer(GL_ARRAY_BUFFER, id));
            glsafe(glBufferData(GL_ARRAY_BUFFER, m_counts[list] * size, data, GL_STATIC_DRAW));
        };
        // the locations are fixed in Light_Vertex_Shader_ES
        auto attribute = [](unsigned int location, int size, unsigned int type, bool normalized, size_t stride, size_t offset) {
            glsafe(glEnableVertexAttribArray(location));
            glsafe(glVertexAttribPointer(location, size, type, normalized ? GL_TRUE : GL_FALSE, static_cast<GLsizei>(stride), reinterpret_cast<const void*>(offset)));
        };
        buffer(m_places_ids[list], PLACE_SIZE, corners);
        attribute(0, 4, GL_UNSIGNED_SHORT, false, PLACE_SIZE, offsetof(toolpaths_corner, position));
        attribute(1, 4, GL_SHORT, false, PLACE_SIZE, offsetof(toolpaths_corner, across));
        buffer(m_colors_ids[list], sizeof(uint32_t), corner_colors);
        attribute(2, 4, GL_UNSIGNED_BYTE, true, sizeof(uint32_t), 0);
    }
    glsafe(glBindVertexArray(curr_vertex_array));
    glsafe(glBindBuffer(GL_ARRAY_BUFFER, curr_array_buffer));
    toolpaths_light_drop_corners(m_ribbons.get());
}

void LightPicture::render(EList list, size_t first, size_t last) const
{
    if (m_vao_ids[list] == 0 || first >= last)
        return;
    const size_t from = toolpaths_light_before(m_ribbons.get(), list, static_cast<uint32_t>(first));
    const size_t to = toolpaths_light_before(m_ribbons.get(), list, static_cast<uint32_t>(std::min<size_t>(last, UINT32_MAX)));
    if (from + 3 > to)
        return;
    int curr_vertex_array = 0;
    glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
    glsafe(glBindVertexArray(m_vao_ids[list]));
    glsafe(glDrawArrays(GL_TRIANGLE_STRIP, static_cast<GLint>(from), static_cast<GLsizei>(to - from)));
    glsafe(glBindVertexArray(curr_vertex_array));
}

} // namespace libvgcode

#endif // ENABLE_OPENGL_ES
