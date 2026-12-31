///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
// ORCA: what ViewerImpl does with the light picture (LightMembers.inc): which lines it is made of, when it is drawn, and what of the full
// picture is left out because it is not in sight.
#include "ViewerImpl.hpp"
#include "LightShaders.hpp"
#include "OpenGLUtils.hpp"
#include "Parallel.hpp"

#include <algorithm>
#include <limits>
#include <vector>

namespace libvgcode {

// ViewerImpl.cpp
unsigned int init_shader(const std::string& shader_name, const char* vertex_shader, const char* fragment_shader, const std::vector<const char*>& fragment_outputs);
uint32_t color_columns(EViewType view_type);

void ViewerImpl::init_light()
{
#ifdef ENABLE_OPENGL_ES
    m_segment_batch.init();
    m_uni_segments_first_segment_id = glGetUniformLocation(m_segments_shader_id, "first_segment");

    m_light_shader_id = init_shader("light", Light_Vertex_Shader_ES, Light_Fragment_Shader_ES, {});
    m_uni_light.low_and_step           = glGetUniformLocation(m_light_shader_id, "low_and_step");
    m_uni_light.reach                  = glGetUniformLocation(m_light_shader_id, "reach");
    m_uni_light.stacked                = glGetUniformLocation(m_light_shader_id, "stacked");
    m_uni_light.view_matrix            = glGetUniformLocation(m_light_shader_id, "view_matrix");
    m_uni_light.view_projection_matrix = glGetUniformLocation(m_light_shader_id, "view_projection_matrix");
    m_uni_light.camera_position        = glGetUniformLocation(m_light_shader_id, "camera_position");
    m_uni_light.light_top_dir          = glGetUniformLocation(m_light_shader_id, "light_top_dir");
    m_uni_light.exposure               = glGetUniformLocation(m_light_shader_id, "exposure");
    m_uni_light.saturation             = glGetUniformLocation(m_light_shader_id, "saturation");
    m_uni_light.layer_colors.init(m_light_shader_id);
    glcheck();
#endif // ENABLE_OPENGL_ES
}

void ViewerImpl::shutdown_light()
{
#ifdef ENABLE_OPENGL_ES
    m_segment_batch.shutdown();
    if (m_light_shader_id != 0)
        glsafe(glDeleteProgram(m_light_shader_id));
    m_light_shader_id = 0;
#endif // ENABLE_OPENGL_ES
}

void ViewerImpl::reset_light()
{
    std::vector<AABox>().swap(m_block_boxes);
    m_seen_segments.clear();
    m_drawn_range = { 0, 0 };
    m_light_outdated = true;
#ifdef ENABLE_OPENGL_ES
    m_light.reset();
    set_outside({}, {});
#endif // ENABLE_OPENGL_ES
}

void ViewerImpl::make_block_boxes()
{
    using V = PathVertices;
    static constexpr const float MAX = std::numeric_limits<float>::max();
    m_block_boxes.assign((m_vertices.size() + V::BLOCK - 1) / V::BLOCK, AABox{ Vec3{ MAX, MAX, MAX }, Vec3{ -MAX, -MAX, -MAX } });
    for_each_part(m_vertices.size(), 16 * V::BLOCK, [&](size_t first, size_t last) {
        auto extend = [&](size_t block, const PathVertex& v) {
            AABox& box = m_block_boxes[block];
            for (size_t k = 0; k < 3; ++k) {
                box[0][k] = std::min(box[0][k], v.position[k]);
                box[1][k] = std::max(box[1][k], v.position[k]);
            }
        };
        // a segment belongs to the block it begins in, and ends at the first vertex of the next one if it is the last
        m_vertices.for_each(first, std::min(last + 1, m_vertices.size()), 1u << V::X | 1u << V::Y | 1u << V::Z, [&](size_t i, const PathVertex& v) {
            if (i < last)
                extend(i / V::BLOCK, v);
            if (i > first && i % V::BLOCK == 0)
                extend(i / V::BLOCK - 1, v);
        });
    });
}

AABox ViewerImpl::get_blocks_box() const
{
    AABox ret = m_block_boxes.front();
    for (const AABox& box : m_block_boxes) {
        for (size_t k = 0; k < 3; ++k) {
            ret[0][k] = std::min(ret[0][k], box[0][k]);
            ret[1][k] = std::max(ret[1][k], box[1][k]);
        }
    }
    return ret;
}

std::vector<std::pair<size_t, size_t>> ViewerImpl::find_seen_segments(const ShownVertices& shown, const Mat4x4& view_matrix, const Mat4x4& projection_matrix, size_t first, size_t last) const
{
    using EKind = ShownVertices::EKind;
    std::vector<std::pair<size_t, size_t>> ret;
    if (first >= last || shown.empty())
        return ret;

    // the four sides of the picture as planes: a place is inside where each of them is positive
    std::array<Vec4, 4> planes{};
    for (size_t c = 0; c < 4; ++c) {
        Vec4 column{ 0.0f, 0.0f, 0.0f, 0.0f };
        for (size_t r = 0; r < 4; ++r) {
            for (size_t k = 0; k < 4; ++k)
                column[r] += projection_matrix[4 * k + r] * view_matrix[4 * c + k];
        }
        planes[0][c] = column[3] + column[0];
        planes[1][c] = column[3] - column[0];
        planes[2][c] = column[3] + column[1];
        planes[3][c] = column[3] - column[1];
    }
    // the boxes go through the middle of the lines, and a line may be drawn a little longer than it is
    static constexpr const float MARGIN = 3.0f;
    auto in_sight = [&](const AABox& box) {
        if (box[0][0] > box[1][0])
            return false; // no line begins in this block
        for (const Vec4& plane : planes) {
            float farthest = plane[3];
            for (size_t k = 0; k < 3; ++k)
                farthest += plane[k] > 0.0f ? plane[k] * (box[1][k] + MARGIN) : plane[k] * (box[0][k] - MARGIN);
            if (farthest < 0.0f)
                return false;
        }
        return true;
    };

    // blocks that follow each other are drawn at once, also over a short gap
    static constexpr const size_t GAP = 2;
    const size_t last_block = (std::min(last, m_vertices.size()) - 1) / PathVertices::BLOCK;
    size_t begin = SIZE_MAX;
    size_t end = 0;
    auto finish = [&]() {
        if (begin == SIZE_MAX)
            return;
        const size_t from = shown.count_before(EKind::Segment, std::max(first, begin * PathVertices::BLOCK));
        const size_t to = shown.count_before(EKind::Segment, std::min(last, end * PathVertices::BLOCK));
        if (from < to)
            ret.emplace_back(from, to);
        begin = SIZE_MAX;
    };
    for (size_t block = first / PathVertices::BLOCK; block <= last_block; ++block) {
        if (!in_sight(m_block_boxes[block]))
            continue;
        if (begin != SIZE_MAX && block > end + GAP)
            finish();
        if (begin == SIZE_MAX)
            begin = block;
        end = block + 1;
    }
    finish();
    return ret;
}

size_t ViewerImpl::count_seen_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)
{
    if (m_vertices.empty())
        return 0;
    apply_pending_updates();
    if (m_block_boxes.empty())
        make_block_boxes();
#ifdef ENABLE_OPENGL_ES
    const ShownVertices& shown = is_outside_enough() ? m_outside : m_shown;
#else
    const ShownVertices& shown = m_shown;
#endif // ENABLE_OPENGL_ES
    size_t ret = 0;
    for (const auto& [first, last] : find_seen_segments(shown, view_matrix, projection_matrix, m_drawn_range[0], m_drawn_range[1]))
        ret += last - first;
    return ret;
}

void ViewerImpl::render_light_or_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position)
{
    if (m_vertices.empty())
        return;
    if (m_block_boxes.empty())
        make_block_boxes();
#ifdef ENABLE_OPENGL_ES
    if (m_light_wanted && has_light_picture()) {
        render_light(view_matrix, projection_matrix, camera_position);
        return;
    }
    m_draws_outside = is_outside_enough();
    m_seen_segments = find_seen_segments(m_draws_outside ? m_outside : m_shown, view_matrix, projection_matrix, m_drawn_range[0], m_drawn_range[1]);
    if (!m_seen_segments.empty())
        render_segments(view_matrix, projection_matrix, camera_position);
    m_seen_segments.clear();
    m_draws_outside = false;
#else
    render_segments(view_matrix, projection_matrix, camera_position);
#endif // ENABLE_OPENGL_ES
}

Mat4x4 ViewerImpl::options_view(const Mat4x4& view_matrix) const
{
    static constexpr const float NEARER_MM = 0.2f;
    Mat4x4 ret = view_matrix;
#ifdef ENABLE_OPENGL_ES
    if (m_light_wanted && has_light_picture())
        ret[14] += NEARER_MM;
#endif // ENABLE_OPENGL_ES
    return ret;
}

// The light picture knows neither cuts nor see-through filaments nor the lights of the realistic view
bool ViewerImpl::has_light_picture() const
{
#ifdef ENABLE_OPENGL_ES
    return !m_vertices.empty() && !m_has_translucent_colors && !m_gloss && m_shadow_intensity == 0.0f &&
           m_clipping_plane[0] == 0.0f && m_clipping_plane[1] == 0.0f && m_clipping_plane[2] == 0.0f;
#else
    return false;
#endif // ENABLE_OPENGL_ES
}

#ifdef ENABLE_OPENGL_ES
bool ViewerImpl::is_outside_enough() const
{
    return !m_outside.empty() && !m_light_outdated && has_light_picture() && m_layers.get_view_range()[0] == 0 && m_drawn_range[1] + 1 >= m_vertices.size();
}

// The list of the segments that can be seen while the print is closed, and its textures as TextureData::set_shown() makes them
void ViewerImpl::set_outside(const std::vector<uint64_t>& seen, const LightPicture::Rules& rules)
{
    using L = LightPicture;
    using EKind = ShownVertices::EKind;
    for (ShownPart& part : m_outside_parts) {
        if (part.tex_id != 0)
            glsafe(glDeleteTextures(1, &part.tex_id));
    }
    m_outside_parts.clear();
    m_outside = ShownVertices();
    if (seen.empty())
        return;

    ShownVertices::Rules outside{};
    for (size_t i = 0; i < rules.size(); ++i)
        outside[i] = rules[i] == L::HIDDEN ? ShownVertices::HIDDEN : ShownVertices::SEGMENT;
    // the lines of the inside that nobody sees are not valid here
    std::vector<unsigned long long> valid = m_valid_lines_bitset.blocks;
    m_vertices.for_each(0, m_vertices.size(), 1u << PathVertices::Look, [&](size_t id, const PathVertex& v) {
        if (rules[size_t(v.type) << 8 | size_t(v.role)] == L::INSIDE && (seen[id / 64] >> (id % 64) & 1) == 0)
            valid[id / 64] &= ~(1ull << (id % 64));
    });
    m_outside = ShownVertices(m_vertices, outside, valid);
    m_outside_parts.resize(m_texture_data.get_count());

    int curr_bound_texture = 0;
    glsafe(glGetIntegerv(GL_TEXTURE_BINDING_2D, &curr_bound_texture));
    int curr_unpack_alignment = 0;
    glsafe(glGetIntegerv(GL_UNPACK_ALIGNMENT, &curr_unpack_alignment));
    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, 1));
    const auto [list, list_size] = m_outside.ids(EKind::Segment);
    const size_t capacity = m_texture_data.max_texture_capacity();
    std::vector<uint32_t> ids;
    for (size_t i = 0; i < m_outside_parts.size(); ++i) {
        ShownPart& part = m_outside_parts[i];
        const size_t offset = i * capacity;
        part.list_first = m_outside.count_before(EKind::Segment, offset);
        size_t last = m_outside.count_before(EKind::Segment, offset + capacity);
        // the segment from the last vertex of a texture into the next one cannot be drawn
        if (i + 1 < m_outside_parts.size() && part.list_first < last && list[last - 1] == offset + capacity - 1)
            --last;
        part.count = last - part.list_first;
        part.visible_count = part.count;
        if (part.count == 0)
            continue;
        // whole rows: what is too much in the last one is never looked at
        const size_t w = std::min(part.count, OpenGLWrapper::max_texture_size());
        const size_t h = (part.count + w - 1) / w;
        ids.assign(w * h, 0);
        std::transform(list + part.list_first, list + last, ids.begin(), [offset](uint32_t id) { return id - static_cast<uint32_t>(offset); });
        glsafe(glGenTextures(1, &part.tex_id));
        glsafe(glBindTexture(GL_TEXTURE_2D, part.tex_id));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST));
        glsafe(glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0));
        glsafe(glTexImage2D(GL_TEXTURE_2D, 0, GL_R32UI, static_cast<GLsizei>(w), static_cast<GLsizei>(h), 0, GL_RED_INTEGER, GL_UNSIGNED_INT, ids.data()));
    }
    glsafe(glBindTexture(GL_TEXTURE_2D, curr_bound_texture));
    glsafe(glPixelStorei(GL_UNPACK_ALIGNMENT, curr_unpack_alignment));
    m_outside.drop_ids();
}

void ViewerImpl::update_light()
{
    using L = LightPicture;
    using Role = EGCodeExtrusionRole;
    L::Rules rules{};
    for (size_t type = 0; type < size_t(EMoveType::COUNT); ++type) {
        for (size_t role = 0; role < size_t(Role::COUNT); ++role) {
            PathVertex v;
            v.type = static_cast<EMoveType>(type);
            v.role = static_cast<Role>(role);
            uint8_t& rule = rules[type << 8 | role];
            if (v.is_travel() || v.is_wipe())
                rule = m_settings.options_visibility[size_t(v.is_travel() ? EOptionType::Travels : EOptionType::Wipes)] ? L::THIN : L::HIDDEN;
            else if (v.is_extrusion() && m_settings.extrusion_roles_visibility[role]) {
                switch (v.role)
                {
                case Role::Perimeter:
                case Role::InternalInfill:
                case Role::SolidInfill:
                case Role::GapFill:
                case Role::InternalBridgeInfill: { rule = L::INSIDE; break; }
                case Role::TopSolidInfill:
                case Role::BottomSurface:
                case Role::BridgeInfill:
                case Role::Ironing:              { rule = L::SURFACE; break; }
                default:                         { rule = L::WALL; break; }
                }
            }
        }
    }
    // with a kind of lines switched off one looks into the print: then everything is drawn
    m_light_closed = true;
    for (const EGCodeExtrusionRole role : get_extrusion_roles())
        m_light_closed &= m_settings.extrusion_roles_visibility[size_t(role)];
    const std::vector<uint64_t> seen = m_light_closed ? L::find_seen(m_vertices, rules) : std::vector<uint64_t>();
    set_outside(seen, rules);
    m_light.make(m_vertices, rules, seen, get_blocks_box(), 0.5f * m_travels_radius, m_layers.count(), color_columns(m_settings.view_type), [this](const PathVertex& v) {
        const Color c = get_vertex_color(v);
        return uint32_t(c[0]) | uint32_t(c[1]) << 8 | uint32_t(c[2]) << 16 | 0xff000000u;
    });
    m_light_outdated = false;
}

void ViewerImpl::render_light(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position)
{
    if (m_light_outdated)
        update_light();

    const size_t first = m_drawn_range[0];
    const size_t last = m_drawn_range[1];
    const Interval& layers = m_layers.get_view_range();
    // where a layer begins, for prints whose layers come one after the other
    const bool in_order = m_layers_in_vertex_order && !m_layer_first_vertex.empty();
    auto layer_begin = [&](size_t layer) {
        const size_t id = layer < m_layer_first_vertex.size() ? m_layer_first_vertex[layer] : m_vertices.size();
        return std::clamp(id, first, std::max(first, last));
    };
    const bool cut_above = last + 1 < m_vertices.size();
    const bool cut_below = layers[0] > 0;

    // what is inside is only seen where the print is cut, and there some layers deep
    const bool closed = in_order && m_light_closed;
    static constexpr const size_t OPEN_LAYERS = 4;

    // the layer the slider is on is what people look at: it is drawn as in the full picture, up to the move that is shown
    const size_t top = cut_above && in_order ? layer_begin(layers[1]) : last;

    int curr_shader;
    glsafe(glGetIntegerv(GL_CURRENT_PROGRAM, &curr_shader));
    const bool curr_cull_face = glIsEnabled(GL_CULL_FACE);
    glsafe(glDisable(GL_CULL_FACE));
    glsafe(glUseProgram(m_light_shader_id));
    Mat4x4 view_projection{};
    for (size_t c = 0; c < 4; ++c) {
        for (size_t r = 0; r < 4; ++r) {
            for (size_t k = 0; k < 4; ++k)
                view_projection[4 * c + r] += projection_matrix[4 * k + r] * view_matrix[4 * c + k];
        }
    }
    glsafe(glUniform4f(m_uni_light.low_and_step, m_light.get_low()[0], m_light.get_low()[1], m_light.get_low()[2], m_light.get_step()));
    glsafe(glUniform1f(m_uni_light.reach, 0.5f * LightPicture::TOLERANCE_MM));
    glsafe(glUniformMatrix4fv(m_uni_light.view_matrix, 1, GL_FALSE, view_matrix.data()));
    glsafe(glUniformMatrix4fv(m_uni_light.view_projection_matrix, 1, GL_FALSE, view_projection.data()));
    glsafe(glUniform3fv(m_uni_light.camera_position, 1, camera_position.data()));
    glsafe(glUniform3fv(m_uni_light.light_top_dir, 1, m_light_top_dir.data()));
    glsafe(glUniform1f(m_uni_light.exposure, m_exposure));
    glsafe(glUniform1f(m_uni_light.saturation, m_saturation));
    set_layer_colors(m_uni_light.layer_colors);

    glsafe(glUniform1i(m_uni_light.stacked, 1));
    m_light.render(LightPicture::Walls, first, top);
    glsafe(glUniform1i(m_uni_light.stacked, 0));
    m_light.render(LightPicture::Surfaces, first, top);
    if (!closed)
        m_light.render(LightPicture::Inside, first, top);
    else {
        if (cut_above)
            m_light.render(LightPicture::Inside, layer_begin(layers[1] > OPEN_LAYERS ? layers[1] - OPEN_LAYERS : 0), top);
        if (cut_below && view_matrix[10] < 0.0f)
            m_light.render(LightPicture::Inside, layer_begin(layers[0]), layer_begin(layers[0] + OPEN_LAYERS));
    }
    if (curr_cull_face)
        glsafe(glEnable(GL_CULL_FACE));
    glsafe(glUseProgram(curr_shader));

    if (top < last) {
        m_seen_segments = find_seen_segments(m_shown, view_matrix, projection_matrix, top, last);
        if (!m_seen_segments.empty())
            render_segments(view_matrix, projection_matrix, camera_position);
        m_seen_segments.clear();
    }
}
#endif // ENABLE_OPENGL_ES

} // namespace libvgcode
