///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "SegmentBatch.hpp"
#include "OpenGLUtils.hpp"

#include <algorithm>
#include <array>
#include <cstdint>
#include <vector>

namespace libvgcode {

// The corners and triangles of SegmentTemplate.cpp
static constexpr const size_t CORNERS = 8;
static constexpr const std::array<uint16_t, 24> INDICES = { 0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6, 0, 6, 1, 5, 4, 7, 5, 7, 6 };
// The indices are 16-bit, and 65535 is not one of them: WebGL takes it for the end of a primitive.
static constexpr const size_t BATCH = 65535 / CORNERS;

void SegmentBatch::init()
{
    if (m_vao_id != 0)
        return;

    std::vector<uint16_t> indices;
    indices.reserve(BATCH * INDICES.size());
    for (size_t i = 0; i < BATCH; ++i) {
        for (const uint16_t index : INDICES)
            indices.push_back(static_cast<uint16_t>(i * CORNERS + index));
    }

    int curr_vertex_array;
    glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
    glsafe(glGenVertexArrays(1, &m_vao_id));
    glsafe(glBindVertexArray(m_vao_id));
    glsafe(glGenBuffers(1, &m_ibo_id));
    glsafe(glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, m_ibo_id));
    glsafe(glBufferData(GL_ELEMENT_ARRAY_BUFFER, indices.size() * sizeof(uint16_t), indices.data(), GL_STATIC_DRAW));
    glsafe(glBindVertexArray(curr_vertex_array));
}

void SegmentBatch::shutdown()
{
    if (m_ibo_id != 0)
        glsafe(glDeleteBuffers(1, &m_ibo_id));
    if (m_vao_id != 0)
        glsafe(glDeleteVertexArrays(1, &m_vao_id));
    m_ibo_id = 0;
    m_vao_id = 0;
}

void SegmentBatch::render(size_t count, int first_segment_id) const
{
    if (m_vao_id == 0)
        return;

    int curr_vertex_array;
    glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
    glsafe(glBindVertexArray(m_vao_id));
    for (size_t first = 0; first < count; first += BATCH) {
        glsafe(glUniform1i(first_segment_id, static_cast<int>(first)));
        glsafe(glDrawElements(GL_TRIANGLES, static_cast<GLsizei>(std::min(count - first, BATCH) * INDICES.size()), GL_UNSIGNED_SHORT, nullptr));
    }
    glsafe(glBindVertexArray(curr_vertex_array));
}

} // namespace libvgcode
