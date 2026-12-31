///|/ Copyright (c) Prusa Research 2023 Enrico Turri @enricoturri1966, Pavel Mikuš @Godrak, Vojtěch Bubník @bubnikv, Oleksandra Iushchenko @YuSanka
///|/
///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#include "ViewerImpl.hpp"
#include "../include/GCodeInputData.hpp"
#include "Shaders.hpp"
#include "ShadersES.hpp"
#include "OpenGLUtils.hpp"
#include "Parallel.hpp"
#include "Utils.hpp"

#include <cstdint>
#include "../include/Types.hpp"
#include <array>
#include "../include/PathVertex.hpp"
#include "Bitset.hpp"
#include "../include/ColorPrint.hpp"
#include <cfloat>
#include <iterator>
#include <map>
#include <assert.h>
#include <optional>
#include <stdexcept>
#include <cstdio>
#include <string>
#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstring>
#include <limits>
#include <mutex>
#include <numeric>
#include <type_traits>
#include <vector>
#include <utility>

namespace libvgcode {

template<class T, class O = T>
using IntegerOnly = std::enable_if_t<std::is_integral<T>::value, O>;

// Rounding up.
// 1.5 is rounded to 2
// 1.49 is rounded to 1
// 0.5 is rounded to 1,
// 0.49 is rounded to 0
// -0.5 is rounded to 0,
// -0.51 is rounded to -1,
// -1.5 is rounded to -1.
// -1.51 is rounded to -2.
// If input is not a valid float (it is infinity NaN or if it does not fit)
// the float to int conversion produces a max int on Intel and +-max int on ARM.
template<typename I>
inline IntegerOnly<I, I> fast_round_up(double a)
{
    // Why does Java Math.round(0.49999999999999994) return 1?
    // https://stackoverflow.com/questions/9902968/why-does-math-round0-49999999999999994-return-1
    return a == 0.49999999999999994 ? I(0) : I(floor(a + 0.5));
}

// Round to a bin with minimum two digits resolution.
// Equivalent to conversion to string with sprintf(buf, "%.2g", value) and conversion back to float, but faster.
static float round_to_bin(const float value)
{
//    assert(value >= 0);
    constexpr float const scale[5]     = { 100.f,  1000.f,  10000.f,  100000.f,  1000000.f };
    constexpr float const invscale[5]  = { 0.01f,  0.001f,  0.0001f,  0.00001f,  0.000001f };
    constexpr float const threshold[5] = { 0.095f, 0.0095f, 0.00095f, 0.000095f, 0.0000095f };
    // Scaling factor, pointer to the tables above.
    int                   i = 0;
    // While the scaling factor is not yet large enough to get two integer digits after scaling and rounding:
    for (; value < threshold[i] && i < 4; ++i);
    // At least on MSVC std::round() calls a complex function, which is pretty expensive.
    // our fast_round_up is much cheaper and it could be inlined.
//    return std::round(value * scale[i]) * invscale[i];
    double a = value * scale[i];
    assert(std::abs(a) < double(std::numeric_limits<int64_t>::max()));
    return fast_round_up<int64_t>(a) * invscale[i];
}

static Mat4x4 inverse(const Mat4x4& m)
{
    // ref: https://stackoverflow.com/questions/1148309/inverting-a-4x4-matrix

    Mat4x4 inv;

    inv[0] = m[5] * m[10] * m[15] -
             m[5] * m[11] * m[14] -
             m[9] * m[6] * m[15] +
             m[9] * m[7] * m[14] +
             m[13] * m[6] * m[11] -
             m[13] * m[7] * m[10];

    inv[4] = -m[4] * m[10] * m[15] +
             m[4] * m[11] * m[14] +
             m[8] * m[6] * m[15] -
             m[8] * m[7] * m[14] -
             m[12] * m[6] * m[11] +
             m[12] * m[7] * m[10];

    inv[8] = m[4] * m[9] * m[15] -
             m[4] * m[11] * m[13] -
             m[8] * m[5] * m[15] +
             m[8] * m[7] * m[13] +
             m[12] * m[5] * m[11] -
             m[12] * m[7] * m[9];

    inv[12] = -m[4] * m[9] * m[14] +
               m[4] * m[10] * m[13] +
               m[8] * m[5] * m[14] -
               m[8] * m[6] * m[13] -
               m[12] * m[5] * m[10] +
               m[12] * m[6] * m[9];

    inv[1] = -m[1] * m[10] * m[15] +
             m[1] * m[11] * m[14] +
             m[9] * m[2] * m[15] -
             m[9] * m[3] * m[14] -
             m[13] * m[2] * m[11] +
             m[13] * m[3] * m[10];

    inv[5] = m[0] * m[10] * m[15] -
             m[0] * m[11] * m[14] -
             m[8] * m[2] * m[15] +
             m[8] * m[3] * m[14] +
             m[12] * m[2] * m[11] -
             m[12] * m[3] * m[10];

    inv[9] = -m[0] * m[9] * m[15] +
             m[0] * m[11] * m[13] +
             m[8] * m[1] * m[15] -
             m[8] * m[3] * m[13] -
             m[12] * m[1] * m[11] +
             m[12] * m[3] * m[9];

    inv[13] = m[0] * m[9] * m[14] -
             m[0] * m[10] * m[13] -
             m[8] * m[1] * m[14] +
             m[8] * m[2] * m[13] +
             m[12] * m[1] * m[10] -
             m[12] * m[2] * m[9];

    inv[2] = m[1] * m[6] * m[15] -
             m[1] * m[7] * m[14] -
             m[5] * m[2] * m[15] +
             m[5] * m[3] * m[14] +
             m[13] * m[2] * m[7] -
             m[13] * m[3] * m[6];

    inv[6] = -m[0] * m[6] * m[15] +
             m[0] * m[7] * m[14] +
             m[4] * m[2] * m[15] -
             m[4] * m[3] * m[14] -
             m[12] * m[2] * m[7] +
             m[12] * m[3] * m[6];

    inv[10] = m[0] * m[5] * m[15] -
              m[0] * m[7] * m[13] -
              m[4] * m[1] * m[15] +
              m[4] * m[3] * m[13] +
              m[12] * m[1] * m[7] -
              m[12] * m[3] * m[5];

    inv[14] = -m[0] * m[5] * m[14] +
              m[0] * m[6] * m[13] +
              m[4] * m[1] * m[14] -
              m[4] * m[2] * m[13] -
              m[12] * m[1] * m[6] +
              m[12] * m[2] * m[5];

    inv[3] = -m[1] * m[6] * m[11] +
             m[1] * m[7] * m[10] +
             m[5] * m[2] * m[11] -
             m[5] * m[3] * m[10] -
             m[9] * m[2] * m[7] +
             m[9] * m[3] * m[6];

    inv[7] = m[0] * m[6] * m[11] -
             m[0] * m[7] * m[10] -
             m[4] * m[2] * m[11] +
             m[4] * m[3] * m[10] +
             m[8] * m[2] * m[7] -
             m[8] * m[3] * m[6];

    inv[11] = -m[0] * m[5] * m[11] +
             m[0] * m[7] * m[9] +
             m[4] * m[1] * m[11] -
             m[4] * m[3] * m[9] -
             m[8] * m[1] * m[7] +
             m[8] * m[3] * m[5];

    inv[15] = m[0] * m[5] * m[10] -
              m[0] * m[6] * m[9] -
              m[4] * m[1] * m[10] +
              m[4] * m[2] * m[9] +
              m[8] * m[1] * m[6] -
              m[8] * m[2] * m[5];

    float det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    assert(det != 0.0f);

    det = 1.0f / det;

    std::array<float, 16> ret = {};
    for (int i = 0; i < 16; ++i) {
        ret[i] = inv[i] * det;
    }

    return ret;
}

std::string check_shader(GLuint handle)
{
    std::string ret;
    GLint params;
    glsafe(glGetShaderiv(handle, GL_COMPILE_STATUS, &params));
    if (params == GL_FALSE) {
        glsafe(glGetShaderiv(handle, GL_INFO_LOG_LENGTH, &params));
        ret.resize(params);
        glsafe(glGetShaderInfoLog(handle, params, &params, ret.data()));
    }
    return ret;
}

std::string check_program(GLuint handle)
{
    std::string ret;
    GLint params;
    glsafe(glGetProgramiv(handle, GL_LINK_STATUS, &params));
    if (params == GL_FALSE) {
        glsafe(glGetProgramiv(handle, GL_INFO_LOG_LENGTH, &params));
        ret.resize(params);
        glsafe(glGetProgramInfoLog(handle, params, &params, ret.data()));
    }
    return ret;
}

// ORCA: fragment_outputs lists the outputs of a fragment shader that writes more than one, in location order
unsigned int init_shader(const std::string& shader_name, const char* vertex_shader, const char* fragment_shader,
                         const std::vector<const char*>& fragment_outputs = {})
{
    const GLuint vs_id = glCreateShader(GL_VERTEX_SHADER);
    glcheck();
    glsafe(glShaderSource(vs_id, 1, &vertex_shader, nullptr));
    glsafe(glCompileShader(vs_id));
    std::string res = check_shader(vs_id);
    if (!res.empty()) {
        glsafe(glDeleteShader(vs_id));
        throw std::runtime_error("LibVGCode: Unable to compile vertex shader:\n" + shader_name + "\n" + res + "\n");
    }

    const GLuint fs_id = glCreateShader(GL_FRAGMENT_SHADER);
    glcheck();
    glsafe(glShaderSource(fs_id, 1, &fragment_shader, nullptr));
    glsafe(glCompileShader(fs_id));
    res = check_shader(fs_id);
    if (!res.empty()) {
        glsafe(glDeleteShader(vs_id));
        glsafe(glDeleteShader(fs_id));
        throw std::runtime_error("LibVGCode: Unable to compile fragment shader:\n" + shader_name + "\n" + res + "\n");
    }

    const GLuint shader_id = glCreateProgram();
    glcheck();
    glsafe(glAttachShader(shader_id, vs_id));
    glsafe(glAttachShader(shader_id, fs_id));
#ifndef ENABLE_OPENGL_ES
    for (size_t i = 0; i < fragment_outputs.size(); ++i)
        glsafe(glBindFragDataLocation(shader_id, static_cast<GLuint>(i), fragment_outputs[i]));
#endif // ENABLE_OPENGL_ES
    glsafe(glLinkProgram(shader_id));
    res = check_program(shader_id);
    if (!res.empty()) {
        glsafe(glDetachShader(shader_id, vs_id));
        glsafe(glDetachShader(shader_id, fs_id));
        glsafe(glDeleteShader(vs_id));
        glsafe(glDeleteShader(fs_id));
        glsafe(glDeleteProgram(shader_id));
        throw std::runtime_error("LibVGCode: Unable to link shader program:\n" + shader_name + "\n" + res + "\n");
    }

    glsafe(glDetachShader(shader_id, vs_id));
    glsafe(glDetachShader(shader_id, fs_id));
    glsafe(glDeleteShader(vs_id));
    glsafe(glDeleteShader(fs_id));
    return shader_id;
}

static void delete_textures(unsigned int& id)
{
    if (id != 0) {
        glsafe(glDeleteTextures(1, &id));
        id = 0;
    }
}

static void delete_buffers(unsigned int& id)
{
    if (id != 0) {
        glsafe(glDeleteBuffers(1, &id));
        id = 0;
    }
}

#ifndef ENABLE_OPENGL_ES
// ORCA: the opaque depth, then the accumulated colors of the translucent segments, see render_translucent().
// Past the units render_segments() and the shadow map take.
static constexpr int TRANSLUCENT_TEXTURE_UNIT = 5;

// ORCA: the source with a #define after its #version line
static std::string with_define(const char* source, const char* define)
{
    const std::string src(source);
    const size_t body = src.find('\n') + 1;
    return src.substr(0, body) + "#define " + define + "\n" + src.substr(body);
}
#endif // ENABLE_OPENGL_ES

static const std::array<Color, size_t(EGCodeExtrusionRole::COUNT)> DEFAULT_EXTRUSION_ROLES_COLORS = { {
    { 230, 179, 179 }, // None
    { 255, 230,  77 }, // Perimeter
    { 255, 125,  56 }, // ExternalPerimeter
    {  31,  31, 255 }, // OverhangPerimeter
    { 176,  48,  41 }, // InternalInfill
    { 150,  84, 204 }, // SolidInfill
    { 240,  64,  64 }, // TopSolidInfill
    { 255, 140, 105 }, // Ironing
    {  77, 128, 186 }, // BridgeInfill
    { 255, 255, 255 }, // GapFill
    {   0, 135, 110 }, // Skirt
    {   0, 255,   0 }, // SupportMaterial
    {   0, 128,   0 }, // SupportMaterialInterface
    { 179, 227, 171 }, // WipeTower
    {  94, 209, 148 },  // Custom
    // ORCA
    { 102,  92, 199 }, // BottomSurface
    {  77, 128, 186 }, // InternalBridgeInfill
    {   0,  59, 110 }, // Brim
    {   0,  64,   0 }, // SupportTransition
    { 128, 128, 128 }, // Mixed
} };

static const std::array<Color, size_t(EOptionType::COUNT)> DEFAULT_OPTIONS_COLORS{ {
    {  56,  72, 155 }, // Travels
    { 255, 255,   0 }, // Wipes
    { 205,  34, 214 }, // Retractions
    {  73, 173, 207 }, // Unretractions
    { 230, 230, 230 }, // Seams
    { 193, 190,  99 }, // ToolChanges
    { 218, 148, 139 }, // ColorChanges
    {  82, 240, 131 }, // PausePrints
    { 226, 210,  67 }  // CustomGCodes
} };

#ifdef ENABLE_OPENGL_ES
static std::pair<size_t, size_t> width_height(size_t count)
{
    std::pair<size_t, size_t> ret;
    ret.first = std::min(count, OpenGLWrapper::max_texture_size());
    size_t rows_count = count / ret.first;
    if (count > rows_count * ret.first)
        ++rows_count;
    ret.second = std::min(rows_count, OpenGLWrapper::max_texture_size());
    return ret;
}

void ViewerImpl::TextureData::init(size_t vertices_count)
{
    if (vertices_count == 0)
        return;

    m_width = std::min(vertices_count, OpenGLWrapper::max_texture_size());
    size_t rows_count = vertices_count / m_width;
    if (vertices_count > rows_count * m_width)
        ++rows_count;
    m_height = std::min(rows_count, OpenGLWrapper::max_texture_size());
    m_count = rows_count / m_height;
    if (rows_count > m_count * m_height)
        ++m_count;

    const std::pair<size_t, size_t> test = width_height(vertices_count);
    assert(test.first == m_width);
    assert(test.second == m_height);

    m_tex_ids = std::vector<TexIds>(m_count);
    m_vertices_count = vertices_count;
}

struct VertexDataFormat { GLint internal_format; GLenum format; GLenum type; };
static constexpr const VertexDataFormat VERTEX_DATA_FORMAT[] = {
    { GL_RGBA32F, GL_RGBA, GL_FLOAT }, { GL_RGBA16F, GL_RGBA, GL_HALF_FLOAT }, { GL_RGBA8, GL_RGBA, GL_UNSIGNED_BYTE }
};

std::pair<unsigned int, size_t>& ViewerImpl::TextureData::texture(EVertexData what, size_t id)
{
    TexIds& ids = m_tex_ids[id];
    return what == EVertexData::Positions ? ids.positions : what == EVertexData::HeightsWidthsAngles ? ids.heights_widths_angles : ids.colors;
}

void ViewerImpl::TextureData::begin(EVertexData what)
{
    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));

    const VertexDataFormat& format = VERTEX_DATA_FORMAT[size_t(what)];
    size_t remaining = m_vertices_count;
    for (size_t i = 0; i < m_count; ++i) {
        std::pair<unsigned int, size_t>& tex = texture(what, i);
        delete_textures(tex.first);
        tex.second = std::min(remaining, max_texture_capacity());
        remaining -= tex.second;
        const auto [w, h] = width_height(tex.second);
        glsafe(glGenTextures(1, &tex.first));
        glsafe(glBindTexture(GL_TEXTURE_2D, tex.first));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0));
        glsafe(glTexImage2D(GL_TEXTURE_2D, 0, format.internal_format, static_cast<GLsizei>(w), static_cast<GLsizei>(h), 0, format.format, format.type, nullptr));
    }
    const size_t size = m_vertices_count * VERTEX_DATA_SIZE[size_t(what)];
    (what == EVertexData::Positions ? m_positions_size : what == EVertexData::HeightsWidthsAngles ? m_height_width_angle_size : m_colors_size) = size;

    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
}

void ViewerImpl::TextureData::write(EVertexData what, size_t first, size_t count, const void* data)
{
    assert(first % m_width == 0 && first + count <= m_vertices_count);

    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));
    int curr_unpack_alignment = 0;
    glsafe(glGetIntegerv(GL_UNPACK_ALIGNMENT, &curr_unpack_alignment));
    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, 1));

    const VertexDataFormat& format = VERTEX_DATA_FORMAT[size_t(what)];
    const char* bytes = static_cast<const char*>(data);
    const size_t capacity = max_texture_capacity();
    while (count > 0) {
        const size_t in_texture = std::min(count, capacity - first % capacity);
        const GLint   row       = static_cast<GLint>(first % capacity / m_width);
        const GLsizei full_rows = static_cast<GLsizei>(in_texture / m_width);
        const GLsizei rest      = static_cast<GLsizei>(in_texture % m_width);
        glsafe(glBindTexture(GL_TEXTURE_2D, texture(what, first / capacity).first));
        if (full_rows > 0)
            glsafe(glTexSubImage2D(GL_TEXTURE_2D, 0, 0, row, static_cast<GLsizei>(m_width), full_rows, format.format, format.type, bytes));
        // the last row may be only partially filled, send it separately
        if (rest > 0)
            glsafe(glTexSubImage2D(GL_TEXTURE_2D, 0, 0, row + full_rows, rest, 1, format.format, format.type,
                bytes + full_rows * m_width * VERTEX_DATA_SIZE[size_t(what)]));
        first += in_texture;
        count -= in_texture;
        bytes += in_texture * VERTEX_DATA_SIZE[size_t(what)];
    }

    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, curr_unpack_alignment));
}

void ViewerImpl::TextureData::set_shown(const ShownVertices& shown, ShownVertices::EKind kind)
{
    const bool segments = kind == ShownVertices::EKind::Segment;
    for (TexIds& ids : m_tex_ids) {
        delete_textures(ids.shown(kind).tex_id);
        ids.shown(kind) = ShownPart();
    }
    size_t& size = segments ? m_enabled_segments_size : m_enabled_options_size;
    size = 0;

    const auto [list, list_size] = shown.ids(kind);
    if (m_count == 0 || list_size == 0)
        return;

    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));
    int curr_unpack_alignment = 0;
    glsafe(glGetIntegerv(GL_UNPACK_ALIGNMENT, &curr_unpack_alignment));

    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, 1));

    const size_t tex_capacity = max_texture_capacity();
    std::vector<uint32_t> shifted;
    size_t first = 0;
    for (size_t id = 0; id < m_count && first < list_size; ++id) {
        // the vertices of this texture are offset <= i < offset + tex_capacity
        const size_t offset = id * tex_capacity;
        const size_t next = id + 1 == m_count ? list_size : shown.count_before(kind, offset + tex_capacity);
        size_t last = next;
        // a segment needs its end too: the one from the last vertex of a texture into the next texture cannot be drawn
        if (segments && id + 1 < m_count && first < last && list[last - 1] == offset + tex_capacity - 1)
            --last;

        ShownPart& part = m_tex_ids[id].shown(kind);
        part.list_first = first;
        part.count = last - first;
        if (part.count > 0) {
            const uint32_t* data = list + first;
            if (offset > 0) {
                shifted.assign(list + first, list + last);
                for (uint32_t& i : shifted)
                    i -= static_cast<uint32_t>(offset);
                data = shifted.data();
            }

            const auto [w, h] = width_height(part.count);
            const size_t full_rows = part.count / w;
            const size_t rest = part.count % w;
            glsafe(glGenTextures(1, &part.tex_id));
            glsafe(glBindTexture(GL_TEXTURE_2D, part.tex_id));
            glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST));
            glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST));
            glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0));
            glsafe(glTexImage2D(GL_TEXTURE_2D, 0, GL_R32UI, static_cast<GLsizei>(w), static_cast<GLsizei>(h), 0, GL_RED_INTEGER, GL_UNSIGNED_INT, nullptr));
            glsafe(glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, static_cast<GLsizei>(w), static_cast<GLsizei>(full_rows), GL_RED_INTEGER, GL_UNSIGNED_INT, data));
            // the last row may be only partially filled, send it separately
            if (rest > 0)
                glsafe(glTexSubImage2D(GL_TEXTURE_2D, 0, 0, static_cast<GLsizei>(full_rows), static_cast<GLsizei>(rest), 1, GL_RED_INTEGER, GL_UNSIGNED_INT, data + full_rows * w));
            size += part.count * sizeof(uint32_t);
        }
        first = next;
    }

    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, curr_unpack_alignment));
}

void ViewerImpl::TextureData::set_visible(ShownVertices::EKind kind, size_t first, size_t last)
{
    for (TexIds& ids : m_tex_ids)
        ids.shown(kind).set_visible(first, last);
}

const ViewerImpl::ShownPart& ViewerImpl::TextureData::get_shown_part(ShownVertices::EKind kind, size_t id) const
{
    assert(id < m_tex_ids.size());
    return kind == ShownVertices::EKind::Segment ? m_tex_ids[id].shown_segments : m_tex_ids[id].shown_options;
}

size_t ViewerImpl::TextureData::get_visible_count(ShownVertices::EKind kind) const
{
    size_t ret = 0;
    for (size_t i = 0; i < m_count; ++i)
        ret += get_shown_part(kind, i).visible_count;
    return ret;
}

void ViewerImpl::TextureData::reset()
{
    for (TexIds& ids : m_tex_ids) {
        delete_textures(ids.shown_options.tex_id);
        delete_textures(ids.shown_segments.tex_id);
        delete_textures(ids.colors.first);
        delete_textures(ids.heights_widths_angles.first);
        delete_textures(ids.positions.first);
    }
    m_tex_ids.clear();

    m_width = 0;
    m_height = 0;
    m_count = 0;
    m_vertices_count = 0;

    m_positions_size = 0;
    m_height_width_angle_size = 0;
    m_colors_size = 0;
    m_enabled_segments_size = 0;
    m_enabled_options_size = 0;
}

std::pair<unsigned int, size_t> ViewerImpl::TextureData::get_positions_tex_id(size_t id) const
{
    assert(id < m_tex_ids.size());
    return m_tex_ids[id].positions;
}

std::pair<unsigned int, size_t> ViewerImpl::TextureData::get_heights_widths_angles_tex_id(size_t id) const
{
    assert(id < m_tex_ids.size());
    return m_tex_ids[id].heights_widths_angles;
}

std::pair<unsigned int, size_t> ViewerImpl::TextureData::get_colors_tex_id(size_t id) const
{
    assert(id < m_tex_ids.size());
    return m_tex_ids[id].colors;
}

size_t ViewerImpl::TextureData::get_used_gpu_memory() const
{
    size_t ret = 0;
    ret += m_positions_size;
    ret += m_height_width_angle_size;
    ret += m_colors_size;
    ret += m_enabled_segments_size;
    ret += m_enabled_options_size;
    return ret;
}
#endif // ENABLE_OPENGL_ES

static void extend_box(AABox& box, const AABox& other)
{
    // each side on its own: other may be empty
    for (int j = 0; j < 3; ++j) {
        box[0][j] = std::min(box[0][j], other[0][j]);
        box[1][j] = std::max(box[1][j], other[1][j]);
    }
}

ViewerImpl::ViewerImpl()
{
    reset_default_extrusion_roles_colors();
    reset_default_options_colors();
}

void ViewerImpl::SegmentsUniforms::init(unsigned int shader_id)
{
    view_matrix            = glGetUniformLocation(shader_id, "view_matrix");
    projection_matrix      = glGetUniformLocation(shader_id, "projection_matrix");
    camera_position        = glGetUniformLocation(shader_id, "camera_position");
    positions_tex          = glGetUniformLocation(shader_id, "position_tex");
    height_width_angle_tex = glGetUniformLocation(shader_id, "height_width_angle_tex");
    colors_tex             = glGetUniformLocation(shader_id, "color_tex");
    segment_index_tex      = glGetUniformLocation(shader_id, "segment_index_tex");
    reverse_order          = glGetUniformLocation(shader_id, "reverse_order");
    instances_count        = glGetUniformLocation(shader_id, "instances_count");
    first_instance         = glGetUniformLocation(shader_id, "first_instance");
    drawn_opacity          = glGetUniformLocation(shader_id, "drawn_opacity");
    // ORCA: section view
    clipping_plane         = glGetUniformLocation(shader_id, "clipping_plane");
}

void ViewerImpl::init(const std::string& opengl_context_version)
{
    if (m_initialized)
        return;

    if (!OpenGLWrapper::load_opengl(opengl_context_version)) {
        if (OpenGLWrapper::is_valid_context())
            throw std::runtime_error("LibVGCode was unable to initialize the GLAD library.\n");
        else {
#ifdef ENABLE_OPENGL_ES
            throw std::runtime_error("LibVGCode requires an OpenGL ES context based on OpenGL ES 3.0 or higher.\n");
#else
            throw std::runtime_error("LibVGCode requires an OpenGL context based on OpenGL 3.2 or higher.\n");
#endif // ENABLE_OPENGL_ES
        }
    }

    // segments shader
#ifdef ENABLE_OPENGL_ES
    m_segments_shader_id = init_shader("segments", Segments_Vertex_Shader_ES, Segments_Fragment_Shader_ES);
#else
    m_segments_shader_id = init_shader("segments", Segments_Vertex_Shader, Segments_Fragment_Shader, { "fragment_color", "oit_reveal", "oit_front" });
    m_uni_segments_oit_pass_id        = glGetUniformLocation(m_segments_shader_id, "oit_pass");
    m_uni_segments_opaque_depth_id    = glGetUniformLocation(m_segments_shader_id, "opaque_depth");
    m_uni_segments_front_depth_id     = glGetUniformLocation(m_segments_shader_id, "front_depth");
    m_uni_segments_oit_depth_range_id = glGetUniformLocation(m_segments_shader_id, "oit_depth_range");
    m_translucent_composite_shader_id = init_shader("translucent_composite", Translucent_Composite_Vertex_Shader, Translucent_Composite_Fragment_Shader);
    m_uni_translucent_composite_accum_tex_id  = glGetUniformLocation(m_translucent_composite_shader_id, "accum_tex");
    m_uni_translucent_composite_reveal_tex_id = glGetUniformLocation(m_translucent_composite_shader_id, "reveal_tex");
    m_uni_translucent_composite_front_tex_id  = glGetUniformLocation(m_translucent_composite_shader_id, "front_tex");
    m_uni_translucent_composite_origin_id     = glGetUniformLocation(m_translucent_composite_shader_id, "origin");
    const std::string depth_vs = with_define(Segments_Vertex_Shader, "DEPTH_ONLY");
    const std::string depth_fs = with_define(Segments_Fragment_Shader, "DEPTH_ONLY");
    m_segments_depth_shader_id = init_shader("segments_depth", depth_vs.c_str(), depth_fs.c_str(), { "fragment_color", "oit_reveal", "oit_front" });
    m_uni_segments_depth.init(m_segments_depth_shader_id);
    m_uni_segments_depth_opaque_depth_id = glGetUniformLocation(m_segments_depth_shader_id, "opaque_depth");
#endif // ENABLE_OPENGL_ES

    m_uni_segments.init(m_segments_shader_id);
    // ORCA: realistic view
    m_uni_segments_shadow_map_id             = glGetUniformLocation(m_segments_shader_id, "shadow_map");
    m_uni_segments_shadow_light_vp_id        = glGetUniformLocation(m_segments_shader_id, "shadow_light_vp");
    m_uni_segments_shadow_intensity_id       = glGetUniformLocation(m_segments_shader_id, "shadow_intensity");
    m_uni_segments_shadow_map_texel_id       = glGetUniformLocation(m_segments_shader_id, "shadow_map_texel");
    m_uni_segments_exposure_id               = glGetUniformLocation(m_segments_shader_id, "exposure");
    m_uni_segments_saturation_id             = glGetUniformLocation(m_segments_shader_id, "saturation");
    m_uni_segments_light_top_dir_id          = glGetUniformLocation(m_segments_shader_id, "light_top_dir");
    m_uni_segments_gloss_id                  = glGetUniformLocation(m_segments_shader_id, "gloss_strength");
    m_uni_segments_layer_colors.init(m_segments_shader_id);
    glcheck();
    assert(m_uni_segments.view_matrix != -1 &&
           m_uni_segments.projection_matrix != -1 &&
           m_uni_segments.camera_position != -1 &&
           m_uni_segments.positions_tex != -1 &&
           m_uni_segments.height_width_angle_tex != -1 &&
           m_uni_segments.colors_tex != -1 &&
           m_uni_segments.segment_index_tex != -1 &&
           m_uni_segments.reverse_order != -1 &&
           m_uni_segments.instances_count != -1 &&
           m_uni_segments.first_instance != -1);

    // ORCA: realistic view
#ifdef ENABLE_OPENGL_ES
    m_segments_caster_shader_id = init_shader("segments_shadow_caster", Segments_Shadow_Caster_Vertex_Shader_ES, Segments_Shadow_Caster_Fragment_Shader_ES);
#else
    m_segments_caster_shader_id = init_shader("segments_shadow_caster", Segments_Shadow_Caster_Vertex_Shader, Segments_Shadow_Caster_Fragment_Shader);
#endif // ENABLE_OPENGL_ES
    m_uni_segments_caster.init(m_segments_caster_shader_id);
    // The caster pulls its vertices from gl_VertexID, but a core profile needs a vertex array bound to draw.
    glsafe(glGenVertexArrays(1, &m_segments_caster_vao_id));
    glcheck();

    m_segment_template.init();
    init_light();

    // options shader
#ifdef ENABLE_OPENGL_ES
    m_options_shader_id = init_shader("options", Options_Vertex_Shader_ES, Options_Fragment_Shader_ES);
#else
    m_options_shader_id = init_shader("options", Options_Vertex_Shader, Options_Fragment_Shader);
#endif // ENABLE_OPENGL_ES

    m_uni_options_view_matrix_id            = glGetUniformLocation(m_options_shader_id, "view_matrix");
    m_uni_options_projection_matrix_id      = glGetUniformLocation(m_options_shader_id, "projection_matrix");
    m_uni_options_positions_tex_id          = glGetUniformLocation(m_options_shader_id, "position_tex");
    m_uni_options_height_width_angle_tex_id = glGetUniformLocation(m_options_shader_id, "height_width_angle_tex");
    m_uni_options_colors_tex_id             = glGetUniformLocation(m_options_shader_id, "color_tex");
    m_uni_options_segment_index_tex_id      = glGetUniformLocation(m_options_shader_id, "segment_index_tex");
    m_uni_options_first_instance_id         = glGetUniformLocation(m_options_shader_id, "first_instance");
    // ORCA: section view
    m_uni_options_clipping_plane_id         = glGetUniformLocation(m_options_shader_id, "clipping_plane");
    m_uni_options_layer_colors.init(m_options_shader_id);
    glcheck();
    assert(m_uni_options_view_matrix_id != -1 &&
           m_uni_options_projection_matrix_id != -1 &&
           m_uni_options_positions_tex_id != -1 &&
           m_uni_options_height_width_angle_tex_id != -1 &&
           m_uni_options_colors_tex_id != -1 &&
           m_uni_options_segment_index_tex_id != -1 &&
           m_uni_options_first_instance_id != -1);

    m_option_template.init(16);

#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    // cog marker shader
#ifdef ENABLE_OPENGL_ES
    m_cog_marker_shader_id = init_shader("cog_marker", Cog_Marker_Vertex_Shader_ES, Cog_Marker_Fragment_Shader_ES);
#else
    m_cog_marker_shader_id = init_shader("cog_marker", Cog_Marker_Vertex_Shader, Cog_Marker_Fragment_Shader);
#endif // ENABLE_OPENGL_ES

    m_uni_cog_marker_world_center_position = glGetUniformLocation(m_cog_marker_shader_id, "world_center_position");
    m_uni_cog_marker_scale_factor          = glGetUniformLocation(m_cog_marker_shader_id, "scale_factor");
    m_uni_cog_marker_view_matrix           = glGetUniformLocation(m_cog_marker_shader_id, "view_matrix");
    m_uni_cog_marker_projection_matrix     = glGetUniformLocation(m_cog_marker_shader_id, "projection_matrix");
    glcheck();
    assert(m_uni_cog_marker_world_center_position != -1 &&
           m_uni_cog_marker_scale_factor != -1 &&
           m_uni_cog_marker_view_matrix != -1 &&
           m_uni_cog_marker_projection_matrix != -1);

    m_cog_marker.init(32, 1.0f);

    // tool marker shader
#ifdef ENABLE_OPENGL_ES
    m_tool_marker_shader_id = init_shader("tool_marker", Tool_Marker_Vertex_Shader_ES, Tool_Marker_Fragment_Shader_ES);
#else
    m_tool_marker_shader_id = init_shader("tool_marker", Tool_Marker_Vertex_Shader, Tool_Marker_Fragment_Shader);
#endif // ENABLE_OPENGL_ES

    m_uni_tool_marker_world_origin      = glGetUniformLocation(m_tool_marker_shader_id, "world_origin");
    m_uni_tool_marker_scale_factor      = glGetUniformLocation(m_tool_marker_shader_id, "scale_factor");
    m_uni_tool_marker_view_matrix       = glGetUniformLocation(m_tool_marker_shader_id, "view_matrix");
    m_uni_tool_marker_projection_matrix = glGetUniformLocation(m_tool_marker_shader_id, "projection_matrix");
    m_uni_tool_marker_color_base        = glGetUniformLocation(m_tool_marker_shader_id, "color_base");

    glcheck();
    assert(m_uni_tool_marker_world_origin != -1 &&
           m_uni_tool_marker_scale_factor != -1 &&
           m_uni_tool_marker_view_matrix != -1 &&
           m_uni_tool_marker_projection_matrix != -1 &&
           m_uni_tool_marker_color_base != -1);

    m_tool_marker.init(32, 2.0f, 4.0f, 1.0f, 8.0f);
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS

    m_initialized = true;
}

void ViewerImpl::shutdown()
{
    reset();
#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    m_tool_marker.shutdown();
    m_cog_marker.shutdown();
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    m_option_template.shutdown();
    m_segment_template.shutdown();
    shutdown_light();
    if (m_options_shader_id != 0) {
        glsafe(glDeleteProgram(m_options_shader_id));
        m_options_shader_id = 0;
    }
    if (m_segments_shader_id != 0) {
        glsafe(glDeleteProgram(m_segments_shader_id));
        m_segments_shader_id = 0;
    }
    if (m_segments_caster_shader_id != 0) {
        glsafe(glDeleteProgram(m_segments_caster_shader_id));
        m_segments_caster_shader_id = 0;
    }
    if (m_segments_caster_vao_id != 0) {
        glsafe(glDeleteVertexArrays(1, &m_segments_caster_vao_id));
        m_segments_caster_vao_id = 0;
    }
#ifndef ENABLE_OPENGL_ES
    if (m_translucent_composite_shader_id != 0) {
        glsafe(glDeleteProgram(m_translucent_composite_shader_id));
        m_translucent_composite_shader_id = 0;
    }
    if (m_segments_depth_shader_id != 0) {
        glsafe(glDeleteProgram(m_segments_depth_shader_id));
        m_segments_depth_shader_id = 0;
    }
#endif // ENABLE_OPENGL_ES
    m_initialized = false;
    OpenGLWrapper::unload_opengl();
}

void ViewerImpl::reset()
{
    m_layers.reset();
    m_view_range.reset();
    m_extrusion_roles.reset();
    m_options.clear();
    m_used_extruders.clear();
    m_total_time = { 0.0f, 0.0f };
    m_travels_time = { 0.0f, 0.0f };
    m_vertices = PathVertices();
    // swap rather than clear: these are sized by the print, and a reset means the memory
    // should go back, not sit reserved until the next load
    m_has_translucent_colors = false;
    for (std::vector<float>& times : m_layer_start_times)
        std::vector<float>().swap(times);
    std::vector<uint32_t>().swap(m_layer_first_vertex);
    m_layers_in_vertex_order = false;
    // BitSet::clear() only zeroes the bits, it keeps the blocks allocated; load() builds a new
    // bitset anyway and it is never read while m_vertices is empty
    m_valid_lines_bitset = BitSet<>();
    m_shown = ShownVertices();
    reset_light();
#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    m_cog_marker.reset();
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS

#ifdef ENABLE_OPENGL_ES
    m_texture_data.reset();
#else
    m_shown_segments = ShownPart();
    m_shown_options = ShownPart();

    m_settings_used_for_ranges = std::nullopt;

    delete_textures(m_enabled_options_tex_id);
    delete_buffers(m_enabled_options_buf_id);
    delete_textures(m_enabled_segments_tex_id);
    delete_buffers(m_enabled_segments_buf_id);
    delete_textures(m_colors_tex_id);
    delete_buffers(m_colors_buf_id);
    delete_textures(m_heights_widths_angles_tex_id);
    delete_buffers(m_heights_widths_angles_buf_id);
    delete_textures(m_positions_tex_id);
    delete_buffers(m_positions_buf_id);
    m_translucent_targets.release();
#endif // ENABLE_OPENGL_ES
}

// On some graphic cards texture buffers using GL_RGB32F format do not work, see:
// https://dev.prusa3d.com/browse/SPE-2411
// https://github.com/prusa3d/PrusaSlicer/issues/12908
// To let all drivers be happy, we use GL_RGBA32F format, so we need to add an extra float
// to position and heights_widths_angles vectors

// The nearest half float. Heights, widths and angles keep 11 significant bits: 0.0002 mm for a line of 0.4 mm.
static uint16_t to_half(float value)
{
    uint32_t bits;
    std::memcpy(&bits, &value, sizeof(bits));
    const uint32_t sign = (bits >> 16) & 0x8000;
    const uint32_t magnitude = bits & 0x7fffffff;
    if (magnitude >= 0x477ff000) // too large, infinite or not a number
        return static_cast<uint16_t>(sign | (magnitude > 0x7f800000 ? 0x7e00 : 0x7c00));
    if (magnitude < 0x38800000) { // smaller than the smallest normal half float
        const float units = std::nearbyint(std::fabs(value) * 16777216.0f); // of 2^-24
        return static_cast<uint16_t>(sign | static_cast<uint32_t>(units));
    }
    // round to even
    const uint32_t rebiased = magnitude - 0x38000000;
    const uint32_t rounded = (rebiased + 0x0fff + ((rebiased >> 13) & 1)) >> 13;
    return static_cast<uint16_t>(sign | rounded);
}

size_t ViewerImpl::vertex_data_part_size() const
{
    static constexpr const size_t WANTED = 65536;
#ifdef ENABLE_OPENGL_ES
    // whole rows
    const size_t row = m_texture_data.row_size();
    size_t ret = std::max<size_t>(WANTED / row, 1) * row;
#else
    size_t ret = WANTED;
#endif // ENABLE_OPENGL_ES
    // and whole words of m_valid_lines_bitset, so that several threads can write to it
    while (ret % 64 != 0)
        ret *= 2;
    return ret;
}

void ViewerImpl::begin_vertex_data(EVertexData what)
{
#ifdef ENABLE_OPENGL_ES
    m_texture_data.begin(what);
#else
    const size_t size = m_vertices.size() * VERTEX_DATA_SIZE[size_t(what)];
    (what == EVertexData::Positions ? m_positions_tex_size : what == EVertexData::HeightsWidthsAngles ? m_height_width_angle_tex_size : m_colors_tex_size) = size;
    const unsigned int id = what == EVertexData::Positions ? m_positions_buf_id : what == EVertexData::HeightsWidthsAngles ? m_heights_widths_angles_buf_id : m_colors_buf_id;
    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, id));
    glsafe(glBufferData(GL_TEXTURE_BUFFER, size, nullptr, GL_STATIC_DRAW));
    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));
#endif // ENABLE_OPENGL_ES
}

void ViewerImpl::write_vertex_data(EVertexData what, size_t first, size_t count, const void* data)
{
#ifdef ENABLE_OPENGL_ES
    m_texture_data.write(what, first, count, data);
#else
    const size_t size = VERTEX_DATA_SIZE[size_t(what)];
    const unsigned int id = what == EVertexData::Positions ? m_positions_buf_id : what == EVertexData::HeightsWidthsAngles ? m_heights_widths_angles_buf_id : m_colors_buf_id;
    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, id));
    glsafe(glBufferSubData(GL_TEXTURE_BUFFER, first * size, count * size, data));
    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));
#endif // ENABLE_OPENGL_ES
}

void ViewerImpl::make_geometry(size_t first, size_t last, bool with_positions, GeometryPart& part)
{
    static constexpr const Vec3 ZERO = { 0.0f, 0.0f, 0.0f };
    static constexpr const uint32_t COLUMNS = 1u << PathVertices::X | 1u << PathVertices::Y | 1u << PathVertices::Z | 1u << PathVertices::Height |
        1u << PathVertices::Width | 1u << PathVertices::Look | 1u << PathVertices::LayerId;

    part.positions.clear();
    part.heights_widths_angles.clear();
    part.heights_widths_angles.reserve(last - first);
    if (with_positions)
        part.positions.reserve(last - first);

    // whether a line is drawn from a vertex to the next one
    auto is_line = [](const PathVertex& v, const PathVertex* next) {
        return next != nullptr && next->position != v.position && next->type == v.type && v.type != EMoveType::Seam;
    };
    Vec3 prev_line = ZERO; // the line which ends at the vertex, if it is a valid one
    // whether a line ends at the previous vertex, at the one before it, and whether the vertex repeats the previous one in place
    bool line_before = false;
    bool line_before_prev = false;
    bool repeated_before = false;
    auto add = [&](size_t i, const PathVertex& v, const PathVertex* next, const PathVertex* after_next) {
        const bool this_line_valid = is_line(v, next);
        // ORCA: whether two lines meet at the vertex, also across the vertex repeated in place that starts a path split
        // where a value the preview colors by changes, see starts_path() in LibVGCodeWrapper.cpp
        const bool repeated = next != nullptr && next->position == v.position && next->type == v.type;
        const bool joint = (line_before || (repeated_before && line_before_prev)) && (this_line_valid || (repeated && is_line(*next, after_next)));
        line_before_prev = line_before;
        line_before = this_line_valid;
        repeated_before = repeated;
        const Vec3 this_line = this_line_valid ? next->position - v.position : ZERO;
        if (i >= first) {
            if (!this_line_valid)
                // the connection is invalid, there should be no line rendered, ever
                m_valid_lines_bitset.reset(i);

            if (with_positions) {
                // ORCA: the last component carries the layer the shaders grey and dim by, plus 0.5 at the joint of two
                // segments, which the shaders read as an int, see joint_a in Segments_Vertex_Shader
                Vec4 position = { v.position[0], v.position[1], v.position[2], static_cast<float>(v.layer_id) + (joint ? 0.5f : 0.0f) };
                if (v.type == EMoveType::Extrude)
                    // push down extrusion vertices by half height to render them at the right z
                    position[2] -= 0.5f * v.height;
                part.positions.push_back(position);
            }

            const float height = v.is_travel() ? m_travels_radius : v.is_wipe() ? m_wipes_radius : v.height;
            const float width  = v.is_travel() ? m_travels_radius : v.is_wipe() ? m_wipes_radius : v.width;
            const float angle  = std::atan2(prev_line[0] * this_line[1] - prev_line[1] * this_line[0], dot(prev_line, this_line));
            // ORCA: Set bias for wipes and options to avoid z-fighting
            const float bias   = v.is_wipe() ? 0.05f : v.is_option() ? 0.1f : 0.0f;
            part.heights_widths_angles.push_back({ to_half(height), to_half(width), to_half(angle), to_half(bias) });
        }
        prev_line = this_line;
    };

    // a vertex is looked at together with the two before and the two after it
    const size_t from = first > 1 ? first - 2 : 0;
    const size_t to = std::min(last + 2, m_vertices.size());
    PathVertex curr;
    PathVertex next;
    m_vertices.for_each(from, to, COLUMNS, [&](size_t i, const PathVertex& after_next) {
        if (i > from + 1)
            add(i - 2, curr, &next, &after_next);
        curr = next;
        next = after_next;
    });
    // at the end of the print there are fewer vertices to look ahead at
    if (to < last + 2 && to - from > 1)
        add(to - 2, curr, &next, nullptr);
    if (to == last)
        add(to - 1, next, nullptr, nullptr);
}

void ViewerImpl::send_geometry(bool with_positions)
{
    if (m_vertices.empty() || m_travels_radius <= 0.0f || m_wipes_radius <= 0.0f)
        return;

    static_assert(sizeof(Vec4) == VERTEX_DATA_SIZE[size_t(EVertexData::Positions)]);
    static_assert(sizeof(std::array<uint16_t, 4>) == VERTEX_DATA_SIZE[size_t(EVertexData::HeightsWidthsAngles)]);
    if (with_positions)
        begin_vertex_data(EVertexData::Positions);
    begin_vertex_data(EVertexData::HeightsWidthsAngles);

    // a part for each thread, then on to the gpu with them, and so on
    const size_t part_size = vertex_data_part_size();
    std::vector<GeometryPart> parts(std::min(threads_count(), (m_vertices.size() + part_size - 1) / part_size));
    for (size_t first = 0; first < m_vertices.size(); first += parts.size() * part_size) {
        for_each_part(std::min(m_vertices.size() - first, parts.size() * part_size), part_size, [&](size_t from, size_t to) {
            make_geometry(first + from, first + to, with_positions, parts[from / part_size]);
        });
        for (size_t i = 0; i < parts.size() && first + i * part_size < m_vertices.size(); ++i) {
            const GeometryPart& part = parts[i];
            if (with_positions)
                write_vertex_data(EVertexData::Positions, first + i * part_size, part.positions.size(), part.positions.data());
            write_vertex_data(EVertexData::HeightsWidthsAngles, first + i * part_size, part.heights_widths_angles.size(), part.heights_widths_angles.data());
        }
    }
}

void ViewerImpl::load(GCodeInputData&& gcode_data)
{
    if (!m_initialized)
        return;

    if (gcode_data.vertices.empty())
        return;

    reset();

    m_vertices = std::move(gcode_data.vertices);
    m_tool_colors = std::move(gcode_data.tools_colors);
    m_color_print_colors = std::move(gcode_data.color_print_colors);

    m_settings.spiral_vase_mode = gcode_data.spiral_vase_mode;

    // summed up when the vertices were added
    const PrintSummary& summary = m_vertices.summary();
    m_layers = summary.layers;
    m_total_time = summary.total_time;
    m_travels_time = summary.travels_time;
    m_layer_first_vertex = summary.layer_first_vertex;
    m_layer_start_times = summary.layer_start_times;
    m_layers_in_vertex_order = summary.layers_in_vertex_order;
    m_extrusion_roles = summary.extrusion_roles;
    m_used_extruders = summary.used_extruders;
    for (size_t i = 0; i < summary.options.size(); ++i) {
        if (summary.options[i])
            m_options.emplace_back(static_cast<EOptionType>(i));
    }

#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    if (const PathVertices::CenterOfGravity& cog = m_vertices.center_of_gravity(); cog.mass > 0.0)
        m_cog_marker.update({ static_cast<float>(cog.moment[0] / cog.mass), static_cast<float>(cog.moment[1] / cog.mass),
            static_cast<float>(cog.moment[2] / cog.mass) }, static_cast<float>(cog.mass));
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS

    // reset segments visibility bitset
    m_valid_lines_bitset = BitSet<>(m_vertices.size());
    m_valid_lines_bitset.setAll();

    if (m_settings.time_mode != ETimeMode::Normal && m_total_time[static_cast<size_t>(m_settings.time_mode)] == 0.0f)
        m_settings.time_mode = ETimeMode::Normal;

#ifdef ENABLE_OPENGL_ES
    m_texture_data.init(m_vertices.size());
#else
    {
        int old_bound_texture = 0;
        glsafe(glGetIntegerv(GL_TEXTURE_BINDING_BUFFER, &old_bound_texture));

        // create (but do not fill) positions buffer (data is set in send_geometry())
        glsafe(glGenBuffers(1, &m_positions_buf_id));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, m_positions_buf_id));
        glsafe(glGenTextures(1, &m_positions_tex_id));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_positions_tex_id));

        // create (but do not fill) height, width and angles buffer (data is set in send_geometry())
        glsafe(glGenBuffers(1, &m_heights_widths_angles_buf_id));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, m_heights_widths_angles_buf_id));
        glsafe(glGenTextures(1, &m_heights_widths_angles_tex_id));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_heights_widths_angles_tex_id));

        // create (but do not fill) colors buffer (data is set in update_colors())
        glsafe(glGenBuffers(1, &m_colors_buf_id));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, m_colors_buf_id));
        glsafe(glGenTextures(1, &m_colors_tex_id));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_colors_tex_id));

        // create (but do not fill) enabled segments buffer (data is set in update_shown_vertices())
        glsafe(glGenBuffers(1, &m_enabled_segments_buf_id));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, m_enabled_segments_buf_id));
        glsafe(glGenTextures(1, &m_enabled_segments_tex_id));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_enabled_segments_tex_id));

        // create (but do not fill) enabled options buffer (data is set in update_shown_vertices())
        glsafe(glGenBuffers(1, &m_enabled_options_buf_id));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, m_enabled_options_buf_id));
        glsafe(glGenTextures(1, &m_enabled_options_tex_id));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_enabled_options_tex_id));

        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, old_bound_texture));
    }
#endif // ENABLE_OPENGL_ES
    send_geometry(true);

    update_view_full_range();
    m_view_range.set_visible(m_view_range.get_enabled());
    update_colors();
    update_enabled_entities();
}

void ViewerImpl::update_enabled_entities()
{
    if (m_vertices.empty())
        return;

    Interval range = m_view_range.get_visible();

    // when top layer only visualization is enabled, we need to render
    // all the toolpaths in the other layers as grayed, so extend the range
    // to contain them
    if (m_settings.top_layer_only_view_range)
        range[0] = m_view_range.get_full()[0];

    // to show the options at the current tool marker position we need to extend the range by one extra step
    if (range[1] < static_cast<uint32_t>(m_vertices.size()) - 1 && m_vertices[range[1]].is_option())
        ++range[1];

    if (m_settings.spiral_vase_mode) {
        // when spiral vase mode is enabled and only one layer is shown, extend the range by one step
        const Interval& layers_range = m_layers.get_view_range();
        if (layers_range[0] > 0 && layers_range[0] == layers_range[1])
            --range[0];
    }

    m_drawn_range = range;
    // a step of the sliders only changes which part of the shown segments and options is drawn
    if (m_shown.empty() || m_shown_options_visibility != m_settings.options_visibility || m_shown_roles_visibility != m_settings.extrusion_roles_visibility)
        update_shown_vertices();

    using EKind = ShownVertices::EKind;
    for (EKind kind : { EKind::Segment, EKind::Option }) {
        const size_t first = m_shown.count_before(kind, range[0]);
        const size_t last = m_shown.count_before(kind, range[1]);
#ifdef ENABLE_OPENGL_ES
        m_texture_data.set_visible(kind, first, last);
#else
        (kind == EKind::Segment ? m_shown_segments : m_shown_options).set_visible(first, last);
#endif // ENABLE_OPENGL_ES
    }

    m_settings.update_enabled_entities = false;
}

void ViewerImpl::update_shown_vertices()
{
    ShownVertices::Rules rules{};
    for (size_t type = 0; type < size_t(EMoveType::COUNT); ++type) {
        for (size_t role = 0; role < size_t(EGCodeExtrusionRole::COUNT); ++role) {
            PathVertex v;
            v.type = static_cast<EMoveType>(type);
            v.role = static_cast<EGCodeExtrusionRole>(role);
            uint8_t& rule = rules[type << 8 | role];
            if (v.is_option())
                rule = m_settings.options_visibility[size_t(move_type_to_option(v.type))] ? ShownVertices::OPTION : ShownVertices::HIDDEN;
            else if (v.is_travel() || v.is_wipe())
                rule = m_settings.options_visibility[size_t(v.is_travel() ? EOptionType::Travels : EOptionType::Wipes)] ? ShownVertices::SEGMENT : ShownVertices::HIDDEN;
            else if (v.is_extrusion())
                rule = m_settings.extrusion_roles_visibility[role] ? ShownVertices::SEGMENT : ShownVertices::HIDDEN;
        }
    }
    m_shown = ShownVertices(m_vertices, rules, m_valid_lines_bitset.blocks);
    m_shown_options_visibility = m_settings.options_visibility;
    m_shown_roles_visibility = m_settings.extrusion_roles_visibility;
    m_light_outdated = true;

    using EKind = ShownVertices::EKind;
    for (EKind kind : { EKind::Segment, EKind::Option }) {
#ifdef ENABLE_OPENGL_ES
        m_texture_data.set_shown(m_shown, kind);
#else
        const auto [list, list_size] = m_shown.ids(kind);
        ShownPart& part = kind == EKind::Segment ? m_shown_segments : m_shown_options;
        part = ShownPart();
        part.count = list_size;
        (kind == EKind::Segment ? m_enabled_segments_tex_size : m_enabled_options_tex_size) = list_size * sizeof(uint32_t);
        const unsigned int buf_id = kind == EKind::Segment ? m_enabled_segments_buf_id : m_enabled_options_buf_id;
        assert(buf_id > 0);
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, buf_id));
        glsafe(glBufferData(GL_TEXTURE_BUFFER, list_size * sizeof(uint32_t), list_size > 0 ? list : nullptr, GL_STATIC_DRAW));
        glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));
#endif // ENABLE_OPENGL_ES
    }
    m_shown.drop_ids();
}

// The columns get_vertex_color() looks at
uint32_t color_columns(EViewType view_type)
{
    using V = PathVertices;
    static constexpr const uint32_t ALWAYS = 1u << V::Look | 1u << V::LayerId;
    switch (view_type)
    {
    case EViewType::FeatureType:
    case EViewType::LayerTimeLinear:
    case EViewType::LayerTimeLogarithmic:
    case EViewType::Tool:
    case EViewType::Summary:
    case EViewType::ColorPrint:               { return ALWAYS; }
    case EViewType::Height:                   { return ALWAYS | 1u << V::Height; }
    case EViewType::Width:                    { return ALWAYS | 1u << V::Width; }
    case EViewType::Speed:                    { return ALWAYS | 1u << V::Feedrate; }
    case EViewType::ActualSpeed:              { return ALWAYS | 1u << V::ActualFeedrate; }
    case EViewType::FanSpeed:                 { return ALWAYS | 1u << V::FanSpeed; }
    case EViewType::Temperature:              { return ALWAYS | 1u << V::Temperature; }
    case EViewType::PressureAdvance:          { return ALWAYS | 1u << V::PressureAdvance; }
    case EViewType::Acceleration:             { return ALWAYS | 1u << V::Acceleration; }
    case EViewType::Jerk:                     { return ALWAYS | 1u << V::Jerk; }
    case EViewType::VolumetricFlowRate:       { return ALWAYS | 1u << V::Feedrate | 1u << V::Mm3PerMm; }
    case EViewType::ActualVolumetricFlowRate: { return ALWAYS | 1u << V::ActualFeedrate | 1u << V::Mm3PerMm; }
    default:                                  { return V::ALL_COLUMNS; }
    }
}

void ViewerImpl::LayerColorsUniforms::init(unsigned int shader_id)
{
    lit_layers       = glGetUniformLocation(shader_id, "lit_layers");
    grey_below_layer = glGetUniformLocation(shader_id, "grey_below_layer");
    dim_brightness   = glGetUniformLocation(shader_id, "dim_brightness");
    kept_vertex      = glGetUniformLocation(shader_id, "kept_vertex");
}

void ViewerImpl::set_layer_colors(const LayerColorsUniforms& uni) const
{
    const size_t top_layer_id = m_settings.top_layer_only_view_range ? m_layers.get_view_range()[1] : 0;
    const bool color_top_layer_only = m_view_range.get_full()[1] != m_view_range.get_visible()[1];

    // ORCA: when dim_previous_layers is enabled, darken every layer (keeping its color) except the
    // one(s) the layer slider is being scrubbed to, so that only those are shown at full brightness.
    // A slider thumb marks a layer as inspected only once it is moved away from
    // its end of the print: the upper one while it is below the last layer (or while the moves
    // slider is not at the end of the layer), the lower one while it is above the first layer, so
    // trimming the print from the bottom lights up the lowest visible layer and using the slider as
    // a range lights up both ends. When neither thumb is moved the whole print is rendered normally.
    // Gated on top-layer-only mode, which the greying path below also keys off of, so that the moves
    // slider still animates normally across all layers when that mode is disabled.
    const Interval& layers_range = m_layers.get_view_range();
    const bool inspecting_top_layer = layers_range[1] + 1 < m_layers.count() || color_top_layer_only;
    const bool inspecting_bottom_layer = layers_range[0] > 0;
    const bool dim_previous_layers = m_settings.dim_previous_layers && m_settings.top_layer_only_view_range &&
                                     !m_layers.empty() && (inspecting_top_layer || inspecting_bottom_layer);

    // Without dimming, the layers below the top one go dark grey while the moves slider is short of
    // the end. Neither touches the inspected layers, nor the first vertex of a spiral vase layer.
    glsafe(glUniform2i(uni.lit_layers, dim_previous_layers && inspecting_bottom_layer ? static_cast<int>(layers_range[0]) : -1,
                                       dim_previous_layers && inspecting_top_layer ? static_cast<int>(layers_range[1]) : -1));
    glsafe(glUniform1i(uni.grey_below_layer, color_top_layer_only ? static_cast<int>(top_layer_id) : 0));
    glsafe(glUniform1f(uni.dim_brightness, dim_previous_layers ? m_settings.dim_previous_layers_brightness : -1.0f));
    glsafe(glUniform1i(uni.kept_vertex, m_settings.spiral_vase_mode ? static_cast<int>(m_view_range.get_enabled()[0]) : -1));
}

void ViewerImpl::update_colors()
{


    if (!m_used_extruders.empty()) {
        // ensure that the number of defined tool colors matches the max id of the used extruders 
        const size_t max_used_extruder_id = 1 + static_cast<size_t>(m_used_extruders.rbegin()->first);
        const size_t tool_colors_size = m_tool_colors.size();
        if (m_tool_colors.size() < max_used_extruder_id) {
            for (size_t i = 0; i < max_used_extruder_id - tool_colors_size; ++i) {
                m_tool_colors.push_back({ DUMMY_COLOR[0], DUMMY_COLOR[1], DUMMY_COLOR[2], 255 });
            }
        }
    }

    update_color_ranges();
    
    // Recalculate "normal" colors of all the vertices for current view settings.
    // If some part of the preview should be rendered in dark grey or dimmed, it is taken
    // care of in the shaders, see set_layer_colors(). That is to avoid the need to recalculate
    // the "normal" color on every slider move.
#if !defined(ENABLE_OPENGL_ES)
    if (m_colors_buf_id != 0)
#endif // ENABLE_OPENGL_ES
    if (!m_vertices.empty()) {
        const size_t part_size = vertex_data_part_size();
        const size_t batch_size = threads_count() * part_size;
        const uint32_t columns = color_columns(m_settings.view_type);
        std::vector<ColorWithAlpha> colors(std::min(batch_size, m_vertices.size()));
        static_assert(sizeof(ColorWithAlpha) == VERTEX_DATA_SIZE[size_t(EVertexData::Colors)]);
        std::atomic<bool> has_translucent_colors{ false };
        begin_vertex_data(EVertexData::Colors);
        for (size_t first = 0; first < m_vertices.size(); first += batch_size) {
            const size_t count = std::min(m_vertices.size() - first, batch_size);
            for_each_part(count, part_size, [&](size_t from, size_t to) {
                bool translucent = false;
                m_vertices.for_each(first + from, first + to, columns, [&](size_t i, const PathVertex& v) {
                    const Color color = get_vertex_color(v);
                    const uint8_t alpha = get_vertex_alpha(v);
                    colors[i - first] = { color[0], color[1], color[2], alpha };
                    translucent |= alpha < 255;
                });
                if (translucent)
                    has_translucent_colors = true;
            });
            write_vertex_data(EVertexData::Colors, first, count, colors.data());
        }
        m_has_translucent_colors = has_translucent_colors;
    }

    m_settings.update_colors = false;
    m_light_outdated = true;
}

void ViewerImpl::apply_pending_updates()
{
    if (m_settings.update_view_full_range)
        update_view_full_range();

    if (m_settings.update_colors)
        update_colors();

    if (m_settings.update_enabled_entities)
        update_enabled_entities();
}

void ViewerImpl::render(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    apply_pending_updates();

    const Mat4x4 inv_view_matrix = inverse(view_matrix);
    const Vec3 camera_position = { inv_view_matrix[12], inv_view_matrix[13], inv_view_matrix[14] };
    render_light_or_segments(view_matrix, projection_matrix, camera_position);
    render_options(options_view(view_matrix), projection_matrix);

#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    if (m_settings.options_visibility[size_t(EOptionType::ToolMarker)])
        render_tool_marker(view_matrix, projection_matrix);
    if (m_settings.options_visibility[size_t(EOptionType::CenterOfGravity)])
        render_cog_marker(view_matrix, projection_matrix);
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS
}

void ViewerImpl::render_shadow_casters(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& light_position)
{
    apply_pending_updates();

    // Only the extrusions and travels cast: the option markers are indicators, not material.
    m_rendering_shadow_casters = true;
    render_segments(view_matrix, projection_matrix, light_position);
    m_rendering_shadow_casters = false;
}

void ViewerImpl::set_shadow_map(int texture_unit, const Mat4x4& light_view_projection, float intensity, float texel_size)
{
    m_shadow_map_texture_unit = texture_unit;
    m_shadow_light_vp = light_view_projection;
    m_shadow_intensity = intensity;
    m_shadow_map_texel = texel_size;
}

void ViewerImpl::set_tone(float exposure, float saturation)
{
    m_exposure = exposure;
    m_saturation = saturation;
}

void ViewerImpl::set_view_type(EViewType type)
{
    m_settings.view_type = type;
    m_settings.update_colors = true;
}

void ViewerImpl::set_time_mode(ETimeMode mode)
{
    m_settings.time_mode = mode;
    m_settings.update_colors = true;
}

void ViewerImpl::set_layers_view_range(Interval::value_type min, Interval::value_type max)
{
    min = std::clamp<Interval::value_type>(min, 0, m_layers.count() - 1);
    max = std::clamp<Interval::value_type>(max, 0, m_layers.count() - 1);
    m_layers.set_view_range(min, max);
    // force immediate update of the full range
    update_view_full_range();
    m_view_range.set_visible(m_view_range.get_enabled());
    m_settings.update_enabled_entities = true;
}

void ViewerImpl::toggle_top_layer_only_view_range()
{
    m_settings.top_layer_only_view_range = !m_settings.top_layer_only_view_range;
    update_view_full_range();
    m_view_range.set_visible(m_view_range.get_enabled());
    m_settings.update_enabled_entities = true;
}

// ORCA: enable/disable darkening of the layers the layer slider is not scrubbed to
void ViewerImpl::set_dim_previous_layers(bool value)
{
    if (m_settings.dim_previous_layers == value)
        return;
    m_settings.dim_previous_layers = value;
}

void ViewerImpl::set_translucent_filaments(bool value)
{
    if (m_settings.translucent_filaments == value)
        return;
    m_settings.translucent_filaments = value;
    m_settings.update_colors = true;
}

// ORCA: set how bright the darkened layers are rendered, 1.0 = unchanged, 0.0 = black
void ViewerImpl::set_dim_previous_layers_brightness(float value)
{
    value = std::clamp(value, 0.0f, 1.0f);
    if (m_settings.dim_previous_layers_brightness == value)
        return;
    m_settings.dim_previous_layers_brightness = value;
}

std::vector<ETimeMode> ViewerImpl::get_time_modes() const
{
    std::vector<ETimeMode> ret;
    for (size_t i = 0; i < TIME_MODES_COUNT; ++i) {
        if (m_total_time[i] > 0.0f)
            ret.push_back(static_cast<ETimeMode>(i));
    }
    return ret;
}

std::vector<uint8_t> ViewerImpl::get_used_extruders_ids() const
{
    std::vector<uint8_t> ret;
    ret.reserve(m_used_extruders.size());
    for (const auto& [id, colors] : m_used_extruders) {
        ret.emplace_back(id);
    }
    return ret;
}

size_t ViewerImpl::get_color_prints_count(uint8_t extruder_id) const
{
    const auto it = m_used_extruders.find(extruder_id);
    return (it == m_used_extruders.end()) ? 0 : it->second.size();
}

std::vector<ColorPrint> ViewerImpl::get_color_prints(uint8_t extruder_id) const
{
    const auto it = m_used_extruders.find(extruder_id);
    return (it == m_used_extruders.end()) ? std::vector<ColorPrint>() : it->second;
}

PathVertex ViewerImpl::get_vertex_at(size_t id) const
{
    if (id >= m_vertices.size())
        return PathVertex::DUMMY_PATH_VERTEX;
    PathVertex ret = m_vertices[id];
    ret.layer_duration = m_layers.get_layer_time(m_settings.time_mode, static_cast<size_t>(ret.layer_id));
    return ret;
}

AABox ViewerImpl::get_bounding_box(const std::vector<EMoveType>& types) const
{
    AABox ret = EMPTY_BOX;
    for (EMoveType type : types) {
        if (type < EMoveType::COUNT && !m_vertices.empty())
            extend_box(ret, m_vertices.summary().type_boxes[size_t(type)]);
    }
    return ret;
}

AABox ViewerImpl::get_extrusion_bounding_box(const std::vector<EGCodeExtrusionRole>& roles) const
{
    AABox ret = EMPTY_BOX;
    for (EGCodeExtrusionRole role : roles) {
        if (role < EGCodeExtrusionRole::COUNT && !m_vertices.empty())
            extend_box(ret, m_vertices.summary().role_boxes[size_t(role)]);
    }
    return ret;
}

bool ViewerImpl::is_option_visible(EOptionType type) const
{
    return m_settings.options_visibility[size_t(type)];
}

void ViewerImpl::toggle_option_visibility(EOptionType type)
{
    m_settings.options_visibility[size_t(type)] = ! m_settings.options_visibility[size_t(type)];
    const Interval old_enabled_range = m_view_range.get_enabled();
    update_view_full_range();
    const Interval& new_enabled_range = m_view_range.get_enabled();
    if (old_enabled_range != new_enabled_range) {
        const Interval& visible_range = m_view_range.get_visible();
        if (old_enabled_range == visible_range)
            m_view_range.set_visible(new_enabled_range);
        else if (m_settings.top_layer_only_view_range && new_enabled_range[0] < visible_range[0])
            m_view_range.set_visible(new_enabled_range[0], visible_range[1]);
    }
    m_settings.update_enabled_entities = true;
    m_settings.update_colors = true;
}

bool ViewerImpl::is_extrusion_role_visible(EGCodeExtrusionRole role) const
{
    return m_settings.extrusion_roles_visibility[size_t(role)];
}

void ViewerImpl::toggle_extrusion_role_visibility(EGCodeExtrusionRole role)
{
    m_settings.extrusion_roles_visibility[size_t(role)] = ! m_settings.extrusion_roles_visibility[size_t(role)];
    update_view_full_range();
    m_settings.update_enabled_entities = true;
    m_settings.update_colors = true;
}

void ViewerImpl::set_view_visible_range(Interval::value_type min, Interval::value_type max)
{
    // force update of the full range, to avoid clamping the visible range with full old values
    // when calling m_view_range.set_visible()
    update_view_full_range();
    m_view_range.set_visible(min, max);
    update_enabled_entities();
}

float ViewerImpl::get_estimated_time_at(size_t id) const
{
    const size_t mode = static_cast<size_t>(m_settings.time_mode);
    if (mode >= TIME_MODES_COUNT || id >= m_vertices.size())
        return 0.0f;
    size_t first = 0;
    float time = 0.0f;
    const size_t layer = static_cast<size_t>(m_vertices[id].layer_id);
    if (layer < m_layer_first_vertex.size() && m_layer_first_vertex[layer] <= id) {
        first = m_layer_first_vertex[layer];
        time = m_layer_start_times[mode][layer];
    }
    std::array<uint32_t, PathVertices::BLOCK> times;
    static_assert(sizeof(float) == sizeof(uint32_t));
    while (first <= id) {
        const size_t count = std::min(id + 1 - first, times.size());
        m_vertices.read_column(static_cast<PathVertices::Column>(PathVertices::Time0 + mode), first, count, times.data());
        for (size_t i = 0; i < count; ++i) {
            float t;
            std::memcpy(&t, &times[i], sizeof(t));
            time += t;
        }
        first += count;
    }
    return time;
}

Color ViewerImpl::get_vertex_color(const PathVertex& v) const
{
    if (v.type == EMoveType::Noop)
        return DUMMY_COLOR;

    if ((v.is_wipe() && (m_settings.view_type != EViewType::Speed && m_settings.view_type != EViewType::ActualSpeed && m_settings.view_type != EViewType::Acceleration && m_settings.view_type != EViewType::Jerk)) || v.is_option())
        return get_option_color(move_type_to_option(v.type));

    switch (m_settings.view_type)
    {
    case EViewType::FeatureType:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : get_extrusion_role_color(v.role);
    }
    case EViewType::Height:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_height_range.get_color_at(v.height);
    }
    case EViewType::Width:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_width_range.get_color_at(v.width);
    }
    case EViewType::Speed:
    {
        return m_speed_range.get_color_at(v.feedrate);
    }
    case EViewType::ActualSpeed:
    {
        return m_actual_speed_range.get_color_at(v.actual_feedrate);
    }
    case EViewType::FanSpeed:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_fan_speed_range.get_color_at(v.fan_speed);
    }
    case EViewType::Temperature:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_temperature_range.get_color_at(v.temperature);
    }
// ORCA: Add Pressure Advance visualization support
    case EViewType::PressureAdvance:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_pressure_advance_range.get_color_at(v.pressure_advance);
    }
    // ORCA: Add Acceleration visualization support
    case EViewType::Acceleration:
    {
        return m_acceleration_range.get_color_at(v.acceleration);
    }
    // ORCA: Add Jerk visualization support
    case EViewType::Jerk:
    {
        return m_jerk_range.get_color_at(v.jerk);
    }
    case EViewType::VolumetricFlowRate:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_volumetric_rate_range.get_color_at(v.volumetric_rate());
    }
    case EViewType::ActualVolumetricFlowRate:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) : m_actual_volumetric_rate_range.get_color_at(v.actual_volumetric_rate());
    }
    case EViewType::LayerTimeLinear:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) :
            m_layer_time_range[0].get_color_at(m_layers.get_layer_time(m_settings.time_mode, static_cast<size_t>(v.layer_id)));
    }
    case EViewType::LayerTimeLogarithmic:
    {
        return v.is_travel() ? get_option_color(move_type_to_option(v.type)) :
            m_layer_time_range[1].get_color_at(m_layers.get_layer_time(m_settings.time_mode, static_cast<size_t>(v.layer_id)));
    }
    case EViewType::Tool:
    {
        // the palette is made long enough for the tools which extrude, a tool may also only travel
        if (static_cast<size_t>(v.extruder_id) >= m_tool_colors.size())
            return DUMMY_COLOR;
        const ColorWithAlpha& color = m_tool_colors[v.extruder_id];
        return { color[0], color[1], color[2] };
    }
    case EViewType::Summary: // ORCA
    case EViewType::ColorPrint:
    {
        if (m_layers.layer_contains_colorprint_options(static_cast<size_t>(v.layer_id)))
            return DUMMY_COLOR;
        const ColorWithAlpha& color = m_color_print_colors[static_cast<size_t>(v.color_id) % m_color_print_colors.size()];
        return { color[0], color[1], color[2] };
    }
    default: { break; }
    }

    return DUMMY_COLOR;
}

// ORCA: only the extrusions colored by filament can be translucent.
uint8_t ViewerImpl::get_vertex_alpha(const PathVertex& v) const
{
    if (!m_settings.translucent_filaments || !v.is_extrusion())
        return 255;

    switch (m_settings.view_type)
    {
    case EViewType::Tool:
        return m_tool_colors[v.extruder_id][3];
    case EViewType::Summary:
    case EViewType::ColorPrint:
        return m_layers.layer_contains_colorprint_options(static_cast<size_t>(v.layer_id)) ? 255 :
            m_color_print_colors[static_cast<size_t>(v.color_id) % m_color_print_colors.size()][3];
    default:
        return 255;
    }
}

void ViewerImpl::set_tool_colors(const PaletteWithAlpha& colors)
{
    m_tool_colors = colors;
    m_settings.update_colors = true;
}

void ViewerImpl::set_color_print_colors(const PaletteWithAlpha& colors)
{
    m_color_print_colors = colors;
    m_settings.update_colors = true;
}

const Color& ViewerImpl::get_extrusion_role_color(EGCodeExtrusionRole role) const
{
    return m_extrusion_roles_colors[size_t(role)];
}

void ViewerImpl::set_extrusion_role_color(EGCodeExtrusionRole role, const Color& color)
{
    m_extrusion_roles_colors[size_t(role)] = color;
    m_settings.update_colors = true;
}

void ViewerImpl::reset_default_extrusion_roles_colors()
{
    m_extrusion_roles_colors = DEFAULT_EXTRUSION_ROLES_COLORS;
}

const Color& ViewerImpl::get_option_color(EOptionType type) const
{
    return m_options_colors[size_t(type)];
}

void ViewerImpl::set_option_color(EOptionType type, const Color& color)
{
    m_options_colors[size_t(type)] = color;
    m_settings.update_colors = true;
}

void ViewerImpl::reset_default_options_colors()
{
    m_options_colors = DEFAULT_OPTIONS_COLORS;
}

const ColorRange& ViewerImpl::get_color_range(EViewType type) const
{
    switch (type)
    {
    case EViewType::Height:                   { return m_height_range; }
    case EViewType::Width:                    { return m_width_range; }
    case EViewType::Speed:                    { return m_speed_range; }
    case EViewType::ActualSpeed:              { return m_actual_speed_range; }
    case EViewType::FanSpeed:                 { return m_fan_speed_range; }
    case EViewType::Temperature:              { return m_temperature_range; }
// ORCA: Add Pressure Advance visualization support
    case EViewType::PressureAdvance:          { return m_pressure_advance_range; }
    // ORCA: Add Acceleration visualization support
    case EViewType::Acceleration:             { return m_acceleration_range; }
    // ORCA: Add Jerk visualization support
    case EViewType::Jerk:                     { return m_jerk_range; }
    case EViewType::VolumetricFlowRate:       { return m_volumetric_rate_range; }
    case EViewType::ActualVolumetricFlowRate: { return m_actual_volumetric_rate_range; }
    case EViewType::LayerTimeLinear:          { return m_layer_time_range[0]; }
    case EViewType::LayerTimeLogarithmic:     { return m_layer_time_range[1]; }
    default:                                  { return ColorRange::DUMMY_COLOR_RANGE; }
    }
}

void ViewerImpl::set_color_range_palette(EViewType type, const Palette& palette)
{
    switch (type)
    {
    case EViewType::Height:                   { m_height_range.set_palette(palette);          break; }
    case EViewType::Width:                    { m_width_range.set_palette(palette);           break; }
    case EViewType::Speed:                    { m_speed_range.set_palette(palette);           break; }
    case EViewType::ActualSpeed:              { m_actual_speed_range.set_palette(palette);    break; }
    case EViewType::FanSpeed:                 { m_fan_speed_range.set_palette(palette);       break; }
    case EViewType::Temperature:              { m_temperature_range.set_palette(palette);     break; }
// ORCA: Add Pressure Advance visualization support
    case EViewType::PressureAdvance:          { m_pressure_advance_range.set_palette(palette); break; }
    // ORCA: Add Acceleration visualization support
    case EViewType::Acceleration:             { m_acceleration_range.set_palette(palette);     break; }
    // ORCA: Add Jerk visualization support
    case EViewType::Jerk:                     { m_jerk_range.set_palette(palette);             break; }
    case EViewType::VolumetricFlowRate:       { m_volumetric_rate_range.set_palette(palette); break; }
    case EViewType::ActualVolumetricFlowRate: { m_actual_volumetric_rate_range.set_palette(palette); break; }
    case EViewType::LayerTimeLinear:          { m_layer_time_range[0].set_palette(palette);   break; }
    case EViewType::LayerTimeLogarithmic:     { m_layer_time_range[1].set_palette(palette);   break; }
    default:                                  { break; }
    }
    m_settings.update_colors = true;
}

void ViewerImpl::set_travels_radius(float radius)
{
    m_travels_radius = std::clamp(radius, MIN_TRAVELS_RADIUS_MM, MAX_TRAVELS_RADIUS_MM);
    update_heights_widths();
}

void ViewerImpl::set_wipes_radius(float radius)
{
    m_wipes_radius = std::clamp(radius, MIN_WIPES_RADIUS_MM, MAX_WIPES_RADIUS_MM);
    update_heights_widths();
}

size_t ViewerImpl::get_used_cpu_memory() const
{
    size_t ret = sizeof(*this);
    ret += m_layers.size_in_bytes_cpu();
    ret += STDVEC_MEMSIZE(m_options, EOptionType);
    ret += m_used_extruders.size() * sizeof(std::map<uint8_t, ColorPrint>::value_type);
    ret += sizeof(m_extrusion_roles_colors);
    ret += sizeof(m_options_colors);
    ret += m_vertices.size_in_bytes_cpu();
    for (const std::vector<float>& times : m_layer_start_times)
        ret += STDVEC_MEMSIZE(times, float);
    ret += STDVEC_MEMSIZE(m_layer_first_vertex, uint32_t);
    ret += m_valid_lines_bitset.size_in_bytes_cpu();
    ret += m_height_range.size_in_bytes_cpu();
    ret += m_width_range.size_in_bytes_cpu();
    ret += m_speed_range.size_in_bytes_cpu();
    ret += m_actual_speed_range.size_in_bytes_cpu();
    ret += m_fan_speed_range.size_in_bytes_cpu();
    ret += m_temperature_range.size_in_bytes_cpu();
    // ORCA: Add Pressure Advance visualization support
    ret += m_pressure_advance_range.size_in_bytes_cpu();
    // ORCA: Add Acceleration visualization support
    ret += m_acceleration_range.size_in_bytes_cpu();
    // ORCA: Add Jerk visualization support
    ret += m_jerk_range.size_in_bytes_cpu();
    ret += m_volumetric_rate_range.size_in_bytes_cpu();
    ret += m_actual_volumetric_rate_range.size_in_bytes_cpu();
    for (size_t i = 0; i < COLOR_RANGE_TYPES_COUNT; ++i) {
        ret += m_layer_time_range[i].size_in_bytes_cpu();
    }
    ret += STDVEC_MEMSIZE(m_tool_colors, ColorWithAlpha);
    ret += STDVEC_MEMSIZE(m_color_print_colors, ColorWithAlpha);
    return ret;
}

size_t ViewerImpl::get_used_gpu_memory() const
{
    size_t ret = 0;
    ret += m_segment_template.size_in_bytes_gpu();
    ret += m_option_template.size_in_bytes_gpu();
#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
    ret += m_tool_marker.size_in_bytes_gpu();
    ret += m_cog_marker.size_in_bytes_gpu();
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS
#ifdef ENABLE_OPENGL_ES
    ret += m_texture_data.get_used_gpu_memory();
#else
    ret += m_positions_tex_size;
    ret += m_height_width_angle_tex_size;
    ret += m_colors_tex_size;
    ret += m_enabled_segments_tex_size;
    ret += m_enabled_options_tex_size;
    ret += m_translucent_targets.size_in_bytes();
#endif // ENABLE_OPENGL_ES
    return ret;
}

static bool is_visible(const PathVertex& v, const Settings& settings)
{
    const EOptionType option_type = move_type_to_option(v.type);
    try
    {
        return (option_type == EOptionType::COUNT) ?
            (v.type == EMoveType::Extrude) ? settings.extrusion_roles_visibility[size_t(v.role)] : false :
            settings.options_visibility[size_t(option_type)];
    }
    catch (...)
    {
        return false;
    }
}

void ViewerImpl::update_view_full_range()
{
    const Interval& layers_range = m_layers.get_view_range();
    const bool travels_visible = m_settings.options_visibility[size_t(EOptionType::Travels)];
    const bool wipes_visible   = m_settings.options_visibility[size_t(EOptionType::Wipes)];

    // every vertex before m_layer_first_vertex[layers_range[0]] has a smaller layer_id, so the loop
    // below would skip all of them anyway
    auto first_it = m_vertices.begin();
    if (layers_range[0] < m_layer_first_vertex.size())
        first_it += m_layer_first_vertex[layers_range[0]];
    while (first_it != m_vertices.end() &&
           (first_it->layer_id < layers_range[0] || !is_visible(*first_it, m_settings))) {
        ++first_it;
    }

    // If the first vertex is an extrusion, add an extra step to properly detect the first segment
    if (first_it != m_vertices.begin() && first_it != m_vertices.end() && first_it->type == EMoveType::Extrude)
        --first_it;

    if (first_it == m_vertices.end())
        m_view_range.set_full(Range());
    else {
        if (travels_visible || wipes_visible) {
            // if the global range starts with a travel/wipe move, extend it to the travel/wipe start
            while (first_it != m_vertices.begin() &&
                   ((travels_visible && first_it->is_travel()) ||
                    (wipes_visible && first_it->is_wipe()))) {
                --first_it;
            }
        }

        auto last_it = first_it;
        // ORCA: skip straight to the layer above the range rather than walking there
        if (m_layers_in_vertex_order && layers_range[1] + 1 < m_layer_first_vertex.size())
            last_it = std::max(first_it, m_vertices.begin() + m_layer_first_vertex[layers_range[1] + 1]);
        else if (m_layers_in_vertex_order)
            last_it = m_vertices.end();
        while (last_it != m_vertices.end() && last_it->layer_id <= layers_range[1]) {
            ++last_it;
        }
        if (last_it != first_it)
            --last_it;

        // remove disabled trailing options, if any 
        auto rev_first_it = std::make_reverse_iterator(first_it);
        if (rev_first_it != m_vertices.rbegin())
            --rev_first_it;
        auto rev_last_it = std::make_reverse_iterator(last_it);
        if (rev_last_it != m_vertices.rbegin())
            --rev_last_it;

        bool reduced = false;
        while (rev_last_it != rev_first_it && !is_visible(*rev_last_it, m_settings)) {
            ++rev_last_it;
            reduced = true;
        }

        if (reduced && rev_last_it != m_vertices.rend())
            last_it = rev_last_it.base() - 1;

        if (travels_visible || wipes_visible) {
            // if the global range ends with a travel/wipe move, extend it to the travel/wipe end
            while (last_it != m_vertices.end() && last_it + 1 != m_vertices.end() &&
                   ((travels_visible && last_it->is_travel() && (last_it + 1)->is_travel()) ||
                    (wipes_visible && last_it->is_wipe() && (last_it + 1)->is_wipe()))) {
                  ++last_it;
            }
        }

        if (first_it != last_it)
            m_view_range.set_full(std::distance(m_vertices.begin(), first_it), std::distance(m_vertices.begin(), last_it));
        else
            m_view_range.set_full(Range());

        if (m_settings.top_layer_only_view_range) {
            const Interval& full_range = m_view_range.get_full();
            const auto range_first_it = m_vertices.begin() + full_range[0];
            auto top_first_it = range_first_it;
            // ORCA: skip straight to the top layer rather than walking there
            if (m_layers_in_vertex_order)
                top_first_it = std::max(top_first_it, m_vertices.begin() + m_layer_first_vertex[layers_range[1]]);
            while (top_first_it != m_vertices.end() && (top_first_it->layer_id < layers_range[1] || !is_visible(*top_first_it, m_settings)))
                ++top_first_it;
            const bool shortened = top_first_it != range_first_it;
            if (shortened)
                --top_first_it;

            // when spiral vase mode is enabled and only one layer is shown, extend the range by one step
            if (m_settings.spiral_vase_mode && layers_range[0] > 0 && layers_range[0] == layers_range[1])
                --top_first_it;
            m_view_range.set_enabled(std::distance(m_vertices.begin(), top_first_it), full_range[1]);
        }
        else
            m_view_range.set_enabled(m_view_range.get_full());
    }

    m_settings.update_view_full_range = false;
}

void ViewerImpl::update_color_ranges()
{
    // Color ranges do not need to be recalculated that often. If the following settings are the same
    // as last time, the current ranges are still valid. The recalculation is quite expensive.
    if (m_settings_used_for_ranges.has_value() &&
        m_settings.extrusion_roles_visibility == m_settings_used_for_ranges->extrusion_roles_visibility &&
        m_settings.options_visibility == m_settings_used_for_ranges->options_visibility)
        return;

    m_width_range.reset();
    m_height_range.reset();
    m_speed_range.reset();
    m_actual_speed_range.reset();
    m_fan_speed_range.reset();
    m_temperature_range.reset();
    // ORCA: Add Pressure Advance visualization support
    m_pressure_advance_range.reset();
    // ORCA: Add Acceleration visualization support
    m_acceleration_range.reset();
    // ORCA: Add Jerk visualization support
    m_jerk_range.reset();
    m_volumetric_rate_range.reset();
    m_actual_volumetric_rate_range.reset();
    m_layer_time_range[0].reset(); // ColorRange::EType::Linear
    m_layer_time_range[1].reset(); // ColorRange::EType::Logarithmic

    // each thread collects its own ranges, joined at the end
    enum : size_t { HEIGHT, WIDTH, VOLUMETRIC, ACTUAL_VOLUMETRIC, FAN, TEMPERATURE, PRESSURE_ADVANCE, SPEED, ACTUAL_SPEED, ACCELERATION, JERK, COUNT };
    const std::array<ColorRange*, COUNT> ranges = { &m_height_range, &m_width_range, &m_volumetric_rate_range, &m_actual_volumetric_rate_range,
        &m_fan_speed_range, &m_temperature_range, &m_pressure_advance_range, &m_speed_range, &m_actual_speed_range, &m_acceleration_range, &m_jerk_range };
    using V = PathVertices;
    static constexpr const uint32_t COLUMNS = 1u << V::Look | 1u << V::Height | 1u << V::Width | 1u << V::Feedrate | 1u << V::ActualFeedrate | 1u << V::Mm3PerMm |
        1u << V::FanSpeed | 1u << V::Temperature | 1u << V::PressureAdvance | 1u << V::Acceleration | 1u << V::Jerk;
    std::mutex mutex;
    for_each_part(m_vertices.size(), 65536, [&](size_t first, size_t last) {
        std::array<ColorRange, COUNT> found;
        m_vertices.for_each(first, last, COLUMNS, [&](size_t, const PathVertex& v) {
            if (v.is_extrusion()) {
                found[HEIGHT].update(round_to_bin(v.height));
                if (!v.is_custom_gcode() || m_settings.extrusion_roles_visibility[size_t(EGCodeExtrusionRole::Custom)]) {
                    found[WIDTH].update(round_to_bin(v.width));
                    found[VOLUMETRIC].update(round_to_bin(v.volumetric_rate()));
                    found[ACTUAL_VOLUMETRIC].update(round_to_bin(v.actual_volumetric_rate()));
                }
                found[FAN].update(round_to_bin(v.fan_speed));
                found[TEMPERATURE].update(round_to_bin(v.temperature));
                // ORCA: Add Pressure Advance visualization support
                if (v.pressure_advance >= 0.0f)
                    found[PRESSURE_ADVANCE].update(v.pressure_advance);
            }
            if ((v.is_travel() && m_settings.options_visibility[size_t(EOptionType::Travels)]) ||
                (v.is_wipe() && m_settings.options_visibility[size_t(EOptionType::Wipes)]) ||
                v.is_extrusion()) {
                found[SPEED].update(v.feedrate);
                found[ACTUAL_SPEED].update(v.actual_feedrate);
                // ORCA: Add Acceleration visualization support
                found[ACCELERATION].update(v.acceleration);
                // ORCA: Add Jerk visualization support
                found[JERK].update(v.jerk);
            }
        });
        std::lock_guard<std::mutex> lock(mutex);
        for (size_t i = 0; i < COUNT; ++i)
            ranges[i]->merge(found[i]);
    });

    const std::vector<float> times = m_layers.get_times(m_settings.time_mode);
    for (size_t i = 0; i < m_layer_time_range.size(); ++i) {
        for (float t : times) {
            m_layer_time_range[i].update(t);
        }
    }

    m_settings_used_for_ranges = m_settings;
}

void ViewerImpl::update_heights_widths()
{
    send_geometry(false);
}

void ViewerImpl::render_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position, bool translucent)
{
    // ORCA: realistic view. The shadow caster pass draws depth only, as does the first order independent pass.
#ifndef ENABLE_OPENGL_ES
    const bool depth_only = m_translucent_pass == 1;
    const unsigned int shader_id = m_rendering_shadow_casters ? m_segments_caster_shader_id : depth_only ? m_segments_depth_shader_id : m_segments_shader_id;
    const SegmentsUniforms& uni = m_rendering_shadow_casters ? m_uni_segments_caster : depth_only ? m_uni_segments_depth : m_uni_segments;
#else
    const bool depth_only = false;
    const unsigned int shader_id = m_rendering_shadow_casters ? m_segments_caster_shader_id : m_segments_shader_id;
    const SegmentsUniforms& uni = m_rendering_shadow_casters ? m_uni_segments_caster : m_uni_segments;
#endif // ENABLE_OPENGL_ES
    if (shader_id == 0)
        return;

#ifdef ENABLE_OPENGL_ES
    if (m_texture_data.get_visible_count(ShownVertices::EKind::Segment) == 0)
#else
    if (m_shown_segments.visible_count == 0)
#endif // ENABLE_OPENGL_ES
        return;

    int curr_active_texture = 0;
    glsafe(glGetIntegerv(GL_ACTIVE_TEXTURE, &curr_active_texture));
    int curr_shader;
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    const bool curr_cull_face = glIsEnabled(GL_CULL_FACE);
    glcheck();

    glsafe(glUseProgram(shader_id));

    glsafe(glUniform1i(uni.positions_tex, 0));
    glsafe(glUniform1i(uni.height_width_angle_tex, 1));
    glsafe(glUniform1i(uni.colors_tex, 2));
    glsafe(glUniform1i(uni.segment_index_tex, 3));
    glsafe(glUniformMatrix4fv(uni.view_matrix, 1, GL_FALSE, view_matrix.data()));
    glsafe(glUniformMatrix4fv(uni.projection_matrix, 1, GL_FALSE, projection_matrix.data()));
    glsafe(glUniform3fv(uni.camera_position, 1, camera_position.data()));
    // ORCA: view_matrix(2,2) > 0 is looking down, where the last segments printed are the nearest.
    // Blending goes the other way, from the farthest.
    const bool reverse_order = (view_matrix[10] > 0.0f) != translucent;
    glsafe(glUniform1i(uni.reverse_order, reverse_order ? 1 : 0));
    // the opaque and the translucent segments are drawn apart, out of the same list
    glsafe(glUniform1i(uni.drawn_opacity, m_rendering_shadow_casters ? 0 : translucent ? 2 : m_has_translucent_colors ? 1 : 0));
    glsafe(glUniform4fv(uni.clipping_plane, 1, m_clipping_plane.data()));
#ifndef ENABLE_OPENGL_ES
    if (depth_only)
        glsafe(glUniform1i(m_uni_segments_depth_opaque_depth_id, TRANSLUCENT_TEXTURE_UNIT));
#endif // ENABLE_OPENGL_ES
    if (!m_rendering_shadow_casters && !depth_only) {
        // ORCA: realistic view
        glsafe(glUniform1i(m_uni_segments_shadow_map_id, m_shadow_map_texture_unit));
        glsafe(glUniformMatrix4fv(m_uni_segments_shadow_light_vp_id, 1, GL_FALSE, m_shadow_light_vp.data()));
        glsafe(glUniform1f(m_uni_segments_shadow_intensity_id, m_shadow_intensity));
        glsafe(glUniform1f(m_uni_segments_shadow_map_texel_id, m_shadow_map_texel));
        glsafe(glUniform1f(m_uni_segments_exposure_id, m_exposure));
        glsafe(glUniform1f(m_uni_segments_saturation_id, m_saturation));
        glsafe(glUniform3fv(m_uni_segments_light_top_dir_id, 1, m_light_top_dir.data()));
        glsafe(glUniform1f(m_uni_segments_gloss_id, m_gloss ? 0.6f : 0.0f));
        set_layer_colors(m_uni_segments_layer_colors);
#ifndef ENABLE_OPENGL_ES
        glsafe(glUniform1i(m_uni_segments_oit_pass_id, m_translucent_pass));
        glsafe(glUniform1i(m_uni_segments_opaque_depth_id, TRANSLUCENT_TEXTURE_UNIT));
        glsafe(glUniform1i(m_uni_segments_front_depth_id, TRANSLUCENT_TEXTURE_UNIT + 1));
        glsafe(glUniform2fv(m_uni_segments_oit_depth_range_id, 1, m_oit_depth_range.data()));
#endif // ENABLE_OPENGL_ES
    }

    // ORCA: the translucent segments neither hide each other nor what is drawn after them. Drawn late in the
    // frame, they cannot count on the depth test the toolpaths left on, which hides them behind opaque ones.
    const bool curr_blend = glIsEnabled(GL_BLEND);
    const bool curr_depth_test = glIsEnabled(GL_DEPTH_TEST);
    std::array<int, 4> curr_blend_func = { 0, 0, 0, 0 };
    std::array<int, 2> curr_blend_equation = { 0, 0 };
    GLboolean curr_depth_mask = GL_TRUE;
    if (translucent) {
        glsafe(glEnable(GL_DEPTH_TEST));
        glsafe(glGetIntegerv(GL_BLEND_SRC_RGB, &curr_blend_func[0]));
        glsafe(glGetIntegerv(GL_BLEND_DST_RGB, &curr_blend_func[1]));
        glsafe(glGetIntegerv(GL_BLEND_SRC_ALPHA, &curr_blend_func[2]));
        glsafe(glGetIntegerv(GL_BLEND_DST_ALPHA, &curr_blend_func[3]));
        glsafe(glGetIntegerv(GL_BLEND_EQUATION_RGB, &curr_blend_equation[0]));
        glsafe(glGetIntegerv(GL_BLEND_EQUATION_ALPHA, &curr_blend_equation[1]));
        glsafe(glGetBooleanv(GL_DEPTH_WRITEMASK, &curr_depth_mask));
        glsafe(glEnable(GL_BLEND));
        // premultiplied, the highlights are not scaled by the opacity; the nearest depth, then sums,
        // in the passes of render_translucent_segments()
        glsafe(glBlendEquation(m_translucent_pass == 1 ? GL_MIN : GL_FUNC_ADD));
        glsafe(glBlendFunc(GL_ONE, m_translucent_pass != 0 ? GL_ONE : GL_ONE_MINUS_SRC_ALPHA));
        glsafe(glDepthMask(GL_FALSE));
    }

    glsafe(glDisable(GL_CULL_FACE));

    auto draw = [this, &uni](const ShownPart& part) {
        const size_t count = part.visible_count;
        glsafe(glUniform1i(uni.instances_count, static_cast<int>(count)));
        glsafe(glUniform1i(uni.first_instance, static_cast<int>(part.visible_first)));
        if (!m_rendering_shadow_casters) {
#ifdef ENABLE_OPENGL_ES
            m_segment_batch.render(count, m_uni_segments_first_segment_id);
#else
            m_segment_template.render(count);
#endif // ENABLE_OPENGL_ES
            return;
        }
        // ORCA: realistic view. 6 vertices per caster ribbon.
        int curr_vertex_array = 0;
        glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
        glsafe(glBindVertexArray(m_segments_caster_vao_id));
        glsafe(glDrawArrays(GL_TRIANGLES, 0, static_cast<GLsizei>(6 * count)));
        glsafe(glBindVertexArray(curr_vertex_array));
    };

#ifdef ENABLE_OPENGL_ES
    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));

    const size_t tex_count = m_texture_data.get_count();
    for (size_t n = 0; n < tex_count; ++n) {
        const size_t i = reverse_order ? tex_count - 1 - n : n;
        const ShownPart& part = segments_part(i);
        if (part.visible_count == 0)
            continue;
        glsafe(glActiveTexture(GL_TEXTURE0));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_positions_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE1));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_heights_widths_angles_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE2));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_colors_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE3));
        glsafe(glBindTexture(GL_TEXTURE_2D, part.tex_id));
        for_each_seen_piece(part, reverse_order, draw);
    }
#else
    std::array<int, 4> curr_bound_texture = { 0, 0, 0, 0 };
    for (int i = 0; i < curr_bound_texture.size(); ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + i));
        glsafe(glGetIntegerv(GL_TEXTURE_BINDING_BUFFER, &curr_bound_texture[i]));
        //assert(curr_bound_texture[i] == 0);
    }

    glsafe(glActiveTexture(GL_TEXTURE0));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_positions_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA32F, m_positions_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE1));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_heights_widths_angles_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA16F, m_heights_widths_angles_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE2));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_colors_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA8, m_colors_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE3));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_enabled_segments_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_R32UI, m_enabled_segments_buf_id));

    draw(m_shown_segments);
#endif // ENABLE_OPENGL_ES

    if (curr_cull_face)
        glsafe(glEnable(GL_CULL_FACE));
    if (translucent) {
        if (!curr_depth_test)
            glsafe(glDisable(GL_DEPTH_TEST));
        glsafe(glDepthMask(curr_depth_mask));
        glsafe(glBlendEquationSeparate(curr_blend_equation[0], curr_blend_equation[1]));
        glsafe(glBlendFuncSeparate(curr_blend_func[0], curr_blend_func[1], curr_blend_func[2], curr_blend_func[3]));
        if (!curr_blend)
            glsafe(glDisable(GL_BLEND));
    }

    glsafe(glUseProgram(curr_shader));
#ifdef ENABLE_OPENGL_ES
    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
#else
    for (int i = 0; i < curr_bound_texture.size(); ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + i));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, curr_bound_texture[i]));
    }
#endif // ENABLE_OPENGL_ES
    glsafe(glActiveTexture(curr_active_texture));
}

void ViewerImpl::render_options(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    if (m_options_shader_id == 0)
        return;

#ifdef ENABLE_OPENGL_ES
    if (m_texture_data.get_visible_count(ShownVertices::EKind::Option) == 0)
#else
    if (m_shown_options.visible_count == 0)
#endif // ENABLE_OPENGL_ES
        return;

    int curr_active_texture = 0;
    glsafe(glGetIntegerv(GL_ACTIVE_TEXTURE, &curr_active_texture));
    int curr_shader;
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    const bool curr_cull_face = glIsEnabled(GL_CULL_FACE);
    glcheck();

    glsafe(glUseProgram(m_options_shader_id));

    glsafe(glUniform1i(m_uni_options_positions_tex_id, 0));
    glsafe(glUniform1i(m_uni_options_height_width_angle_tex_id, 1));
    glsafe(glUniform1i(m_uni_options_colors_tex_id, 2));
    glsafe(glUniform1i(m_uni_options_segment_index_tex_id, 3));
    glsafe(glUniformMatrix4fv(m_uni_options_view_matrix_id, 1, GL_FALSE, view_matrix.data()));
    glsafe(glUniformMatrix4fv(m_uni_options_projection_matrix_id, 1, GL_FALSE, projection_matrix.data()));
    glsafe(glUniform4fv(m_uni_options_clipping_plane_id, 1, m_clipping_plane.data()));
    set_layer_colors(m_uni_options_layer_colors);

    glsafe(glEnable(GL_CULL_FACE));

#ifdef ENABLE_OPENGL_ES
    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));

    for (size_t i = 0; i < m_texture_data.get_count(); ++i) {
        const ShownPart& part = m_texture_data.get_shown_part(ShownVertices::EKind::Option, i);
        if (part.visible_count == 0)
            continue;
        glsafe(glActiveTexture(GL_TEXTURE0));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_positions_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE1));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_heights_widths_angles_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE2));
        glsafe(glBindTexture(GL_TEXTURE_2D, m_texture_data.get_colors_tex_id(i).first));
        glsafe(glActiveTexture(GL_TEXTURE3));
        glsafe(glBindTexture(GL_TEXTURE_2D, part.tex_id));
        glsafe(glUniform1i(m_uni_options_first_instance_id, static_cast<int>(part.visible_first)));
        m_option_template.render(part.visible_count);
    }
#else
    std::array<int, 4> curr_bound_texture = { 0, 0, 0, 0 };
    for (int i = 0; i < curr_bound_texture.size(); ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + i));
        glsafe(glGetIntegerv(GL_TEXTURE_BINDING_BUFFER, &curr_bound_texture[i]));
        //assert(curr_bound_texture[i] == 0);
    }

    glsafe(glActiveTexture(GL_TEXTURE0));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_positions_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA32F, m_positions_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE1));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_heights_widths_angles_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA16F, m_heights_widths_angles_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE2));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_colors_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_RGBA8, m_colors_buf_id));
    glsafe(glActiveTexture(GL_TEXTURE3));
    glsafe(glBindTexture(GL_TEXTURE_BUFFER, m_enabled_options_tex_id));
    glsafe(glTexBuffer(GL_TEXTURE_BUFFER, GL_R32UI, m_enabled_options_buf_id));

    glsafe(glUniform1i(m_uni_options_first_instance_id, static_cast<int>(m_shown_options.visible_first)));
    m_option_template.render(m_shown_options.visible_count);
#endif // ENABLE_OPENGL_ES

    if (!curr_cull_face)
        glsafe(glDisable(GL_CULL_FACE));

    glsafe(glUseProgram(curr_shader));
#ifdef ENABLE_OPENGL_ES
    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
#else
    for (int i = 0; i < curr_bound_texture.size(); ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + i));
        glsafe(glBindTexture(GL_TEXTURE_BUFFER, curr_bound_texture[i]));
    }
#endif // ENABLE_OPENGL_ES
    glsafe(glActiveTexture(curr_active_texture));
}

#ifndef ENABLE_OPENGL_ES
bool ViewerImpl::TranslucentTargets::update(int width, int height)
{
    if (unsupported || width <= 0 || height <= 0)
        return false;
    if (fbo != 0 && size[0] == width && size[1] == height)
        return true;

    release();
    size = { width, height };

    int curr_texture = 0;
    int curr_draw_fbo = 0;
    int curr_read_fbo = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_texture));
    glsafe(glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &curr_draw_fbo));
    glsafe(glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING, &curr_read_fbo));

    auto make_texture = [width, height](unsigned int& id, GLenum internal_format, GLenum format, GLenum type) {
        glsafe(glGenTextures(1, &id));
        glsafe(glBindTexture(GL_TEXTURE_2D, id));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0));
        glsafe(glTexImage2D(GL_TEXTURE_2D, 0, internal_format, width, height, 0, format, type, nullptr));
    };
    const GLenum buffers[3] = { GL_COLOR_ATTACHMENT0, GL_COLOR_ATTACHMENT1, GL_COLOR_ATTACHMENT2 };

    make_texture(depth_tex, GL_DEPTH_COMPONENT24, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT);
    make_texture(accum_tex, GL_RGBA16F, GL_RGBA, GL_FLOAT);
    make_texture(reveal_tex, GL_R16F, GL_RED, GL_FLOAT);
    make_texture(front_tex, GL_RGBA16F, GL_RGBA, GL_FLOAT);
    make_texture(front_depth_tex, GL_R32F, GL_RED, GL_FLOAT);
    glsafe(glGenFramebuffers(1, &front_depth_fbo));
    glsafe(glBindFramebuffer(GL_FRAMEBUFFER, front_depth_fbo));
    glsafe(glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, front_depth_tex, 0));
    glsafe(glDrawBuffers(1, buffers));
    bool complete = glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    glsafe(glGenFramebuffers(1, &fbo));
    glsafe(glBindFramebuffer(GL_FRAMEBUFFER, fbo));
    glsafe(glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, accum_tex, 0));
    glsafe(glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT1, GL_TEXTURE_2D, reveal_tex, 0));
    glsafe(glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT2, GL_TEXTURE_2D, front_tex, 0));
    glsafe(glDrawBuffers(3, buffers));
    complete = complete && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;

    glsafe(glBindTexture(GL_TEXTURE_2D, curr_texture));
    glsafe(glBindFramebuffer(GL_DRAW_FRAMEBUFFER, curr_draw_fbo));
    glsafe(glBindFramebuffer(GL_READ_FRAMEBUFFER, curr_read_fbo));

    if (!complete) {
        release();
        unsupported = true;
    }
    return complete;
}

void ViewerImpl::TranslucentTargets::release()
{
    for (unsigned int* id : { &fbo, &front_depth_fbo }) {
        if (*id != 0) {
            glsafe(glDeleteFramebuffers(1, id));
            *id = 0;
        }
    }
    delete_textures(accum_tex);
    delete_textures(reveal_tex);
    delete_textures(front_tex);
    delete_textures(depth_tex);
    delete_textures(front_depth_tex);
    size = { 0, 0 };
}

size_t ViewerImpl::TranslucentTargets::size_in_bytes() const
{
    // RGBA16F, R16F, RGBA16F, a 24 bit depth and R32F
    return static_cast<size_t>(size[0]) * static_cast<size_t>(size[1]) * (8 + 2 + 8 + 4 + 4);
}
#endif // ENABLE_OPENGL_ES

void ViewerImpl::render_translucent(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    apply_pending_updates();
    if (!m_has_translucent_colors)
        return;

    const Mat4x4 inv_view_matrix = inverse(view_matrix);
    render_translucent_segments(view_matrix, projection_matrix, { inv_view_matrix[12], inv_view_matrix[13], inv_view_matrix[14] });
}

void ViewerImpl::render_translucent_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position)
{
#ifndef ENABLE_OPENGL_ES
    // ORCA: the order independent path, whose targets are as large as the canvas: the nearest translucent surface
    // over the weighted blended order independent transparency (McGuire and Bavoil, 2013) of the others. Blended in
    // print order, even one color shows the order, its surfaces being shaded apart.
    std::array<int, 4> viewport = { 0, 0, 0, 0 };
    int draw_fbo = 0;
    int read_fbo = 0;
    int samples = 0;
    glsafe(glGetIntegerv(GL_VIEWPORT, viewport.data()));
    glsafe(glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &draw_fbo));
    glsafe(glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING, &read_fbo));
    glsafe(glGetIntegerv(GL_SAMPLES, &samples));
    // the depth of a multisampled framebuffer object cannot be copied into a texture
    if ((read_fbo != 0 && samples > 0) || !m_translucent_targets.update(viewport[2], viewport[3])) {
        render_segments(view_matrix, projection_matrix, camera_position, true);
        return;
    }
    const TranslucentTargets& targets = m_translucent_targets;
    const int width = viewport[2];
    const int height = viewport[3];

    int curr_active_texture = 0;
    std::array<int, 3> curr_textures = { 0, 0, 0 };
    glsafe(glGetIntegerv(GL_ACTIVE_TEXTURE, &curr_active_texture));
    for (int i = 0; i < 3; ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT + i));
        glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_textures[i]));
    }

    // the opaque scene, to hide the translucent segments behind it
    glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT));
    glsafe(glBindTexture(GL_TEXTURE_2D, targets.depth_tex));
    glsafe(glCopyTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, viewport[0], viewport[1], width, height));

    // the weights fall with the depth across the extrusions
    float near_z = FLT_MAX;
    float far_z = -FLT_MAX;
    const AABox& extrusions_box = m_vertices.summary().type_boxes[size_t(EMoveType::Extrude)];
    for (int i = 0; i < 8; ++i) {
        const Vec3 p = { extrusions_box[i & 1][0], extrusions_box[(i >> 1) & 1][1], extrusions_box[(i >> 2) & 1][2] };
        const float z = -(view_matrix[2] * p[0] + view_matrix[6] * p[1] + view_matrix[10] * p[2] + view_matrix[14]);
        near_z = std::min(near_z, z);
        far_z = std::max(far_z, z);
    }
    m_oit_depth_range = { near_z, std::max(far_z, near_z + 1.0f) };

    // the depth of the nearest translucent surface, as the fragments see it, kept by GL_MIN
    const std::array<float, 4> zero = { 0.0f, 0.0f, 0.0f, 0.0f };
    const std::array<float, 4> one = { 1.0f, 1.0f, 1.0f, 1.0f };
    glsafe(glBindFramebuffer(GL_DRAW_FRAMEBUFFER, targets.front_depth_fbo));
    glsafe(glViewport(0, 0, width, height));
    glsafe(glClearBufferfv(GL_COLOR, 0, one.data()));
    m_translucent_pass = 1;
    render_segments(view_matrix, projection_matrix, camera_position, true);
    glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT + 1));
    glsafe(glBindTexture(GL_TEXTURE_2D, targets.front_depth_tex));

    // that surface apart, the others summed
    glsafe(glBindFramebuffer(GL_DRAW_FRAMEBUFFER, targets.fbo));
    for (int i = 0; i < 3; ++i)
        glsafe(glClearBufferfv(GL_COLOR, i, zero.data()));
    m_translucent_pass = 2;
    render_segments(view_matrix, projection_matrix, camera_position, true);
    m_translucent_pass = 0;

    glsafe(glBindFramebuffer(GL_DRAW_FRAMEBUFFER, draw_fbo));
    glsafe(glBindFramebuffer(GL_READ_FRAMEBUFFER, read_fbo));
    glsafe(glViewport(viewport[0], viewport[1], width, height));

    // composite over the scene
    int curr_shader = 0;
    int curr_vertex_array = 0;
    std::array<int, 4> curr_blend_func = { 0, 0, 0, 0 };
    GLboolean curr_depth_mask = GL_TRUE;
    const bool curr_blend = glIsEnabled(GL_BLEND);
    const bool curr_depth_test = glIsEnabled(GL_DEPTH_TEST);
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    glsafe(glGetIntegerv(GL_VERTEX_ARRAY_BINDING, &curr_vertex_array));
    glsafe(glGetIntegerv(GL_BLEND_SRC_RGB, &curr_blend_func[0]));
    glsafe(glGetIntegerv(GL_BLEND_DST_RGB, &curr_blend_func[1]));
    glsafe(glGetIntegerv(GL_BLEND_SRC_ALPHA, &curr_blend_func[2]));
    glsafe(glGetIntegerv(GL_BLEND_DST_ALPHA, &curr_blend_func[3]));
    glsafe(glGetBooleanv(GL_DEPTH_WRITEMASK, &curr_depth_mask));

    glsafe(glUseProgram(m_translucent_composite_shader_id));
    glsafe(glUniform1i(m_uni_translucent_composite_accum_tex_id, TRANSLUCENT_TEXTURE_UNIT));
    glsafe(glUniform1i(m_uni_translucent_composite_reveal_tex_id, TRANSLUCENT_TEXTURE_UNIT + 1));
    glsafe(glUniform1i(m_uni_translucent_composite_front_tex_id, TRANSLUCENT_TEXTURE_UNIT + 2));
    glsafe(glUniform2i(m_uni_translucent_composite_origin_id, viewport[0], viewport[1]));
    glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT));
    glsafe(glBindTexture(GL_TEXTURE_2D, targets.accum_tex));
    glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT + 1));
    glsafe(glBindTexture(GL_TEXTURE_2D, targets.reveal_tex));
    glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT + 2));
    glsafe(glBindTexture(GL_TEXTURE_2D, targets.front_tex));
    glsafe(glEnable(GL_BLEND));
    glsafe(glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA));
    glsafe(glDisable(GL_DEPTH_TEST));
    glsafe(glDepthMask(GL_FALSE));
    glsafe(glBindVertexArray(m_segments_caster_vao_id));
    glsafe(glDrawArrays(GL_TRIANGLES, 0, 3));

    glsafe(glBindVertexArray(curr_vertex_array));
    glsafe(glDepthMask(curr_depth_mask));
    if (curr_depth_test)
        glsafe(glEnable(GL_DEPTH_TEST));
    glsafe(glBlendFuncSeparate(curr_blend_func[0], curr_blend_func[1], curr_blend_func[2], curr_blend_func[3]));
    if (!curr_blend)
        glsafe(glDisable(GL_BLEND));
    glsafe(glUseProgram(curr_shader));
    for (int i = 0; i < 3; ++i) {
        glsafe(glActiveTexture(GL_TEXTURE0 + TRANSLUCENT_TEXTURE_UNIT + i));
        glsafe(glBindTexture(GL_TEXTURE_2D, curr_textures[i]));
    }
    glsafe(glActiveTexture(curr_active_texture));
#else
    render_segments(view_matrix, projection_matrix, camera_position, true);
#endif // ENABLE_OPENGL_ES
}

#if VGCODE_ENABLE_COG_AND_TOOL_MARKERS
void ViewerImpl::render_cog_marker(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    if (m_cog_marker_shader_id == 0)
        return;

    int curr_shader;
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    const bool curr_cull_face = glIsEnabled(GL_CULL_FACE);
    const bool curr_depth_test = glIsEnabled(GL_DEPTH_TEST);
    glcheck();

    glsafe(glEnable(GL_CULL_FACE));
    glsafe(glDisable(GL_DEPTH_TEST));

    glsafe(glUseProgram(m_cog_marker_shader_id));

    glsafe(glUniform3fv(m_uni_cog_marker_world_center_position, 1, m_cog_marker.get_position().data()));
    glsafe(glUniform1f(m_uni_cog_marker_scale_factor, m_cog_marker_scale_factor));
    glsafe(glUniformMatrix4fv(m_uni_cog_marker_view_matrix, 1, GL_FALSE, view_matrix.data()));
    glsafe(glUniformMatrix4fv(m_uni_cog_marker_projection_matrix, 1, GL_FALSE, projection_matrix.data()));

    m_cog_marker.render();

    if (curr_depth_test)
        glsafe(glEnable(GL_DEPTH_TEST));
    if (!curr_cull_face)
        glsafe(glDisable(GL_CULL_FACE));

    glsafe(glUseProgram(curr_shader));
}

void ViewerImpl::render_tool_marker(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    if (m_tool_marker_shader_id == 0)
        return;

    if (m_view_range.get_visible()[1] == m_view_range.get_enabled()[1])
        return;

    m_tool_marker.set_position(get_current_vertex().position);

    int curr_shader;
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    const bool curr_cull_face = glIsEnabled(GL_CULL_FACE);
    GLboolean curr_depth_mask;
    glsafe(glGetBooleanv(GL_DEPTH_WRITEMASK, &curr_depth_mask));
    const bool curr_blend = glIsEnabled(GL_BLEND);
    glcheck();
    int curr_blend_func;
    glsafe(glGetIntegerv(GL_BLEND_SRC_ALPHA, &curr_blend_func));

    glsafe(glDisable(GL_CULL_FACE));
    glsafe(glDepthMask(GL_FALSE));
    glsafe(glEnable(GL_BLEND));
    glsafe(glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA));

    glsafe(glUseProgram(m_tool_marker_shader_id));

    const Vec3& origin = m_tool_marker.get_position();
    const Vec3 offset = { 0.0f, 0.0f, m_tool_marker.get_offset_z() };
    const Vec3 position = origin + offset;
    glsafe(glUniform3fv(m_uni_tool_marker_world_origin, 1, position.data()));
    glsafe(glUniform1f(m_uni_tool_marker_scale_factor, m_tool_marker_scale_factor));
    glsafe(glUniformMatrix4fv(m_uni_tool_marker_view_matrix, 1, GL_FALSE, view_matrix.data()));
    glsafe(glUniformMatrix4fv(m_uni_tool_marker_projection_matrix, 1, GL_FALSE, projection_matrix.data()));
    const Color& color = m_tool_marker.get_color();
    glsafe(glUniform4f(m_uni_tool_marker_color_base, color[0], color[1], color[2], m_tool_marker.get_alpha()));

    m_tool_marker.render();

    glsafe(glBlendFunc(GL_SRC_ALPHA, curr_blend_func));
    if (!curr_blend)
        glsafe(glDisable(GL_BLEND));
    if (curr_depth_mask == GL_TRUE)
        glsafe(glDepthMask(GL_TRUE));
    if (curr_cull_face)
        glsafe(glEnable(GL_CULL_FACE));

    glsafe(glUseProgram(curr_shader));
}
#endif // VGCODE_ENABLE_COG_AND_TOOL_MARKERS

} // namespace libvgcode
