///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_LIGHTPICTURE_HPP
#define VGCODE_LIGHTPICTURE_HPP

#ifdef ENABLE_OPENGL_ES

#include "../include/PathVertices.hpp"

#include <array>
#include <cstddef>
#include <functional>
#include <memory>
#include <vector>

struct toolpaths_ribbons;

namespace libvgcode {

//
// ORCA: a picture of the print that is quick to draw, for the time while the view or a slider is moved. The lines that can
// be seen from outside are ribbons of two corners a point, straightened a little (src/toolpaths/src/light.rs), whose places
// are computed beforehand: 3DBenchy needs a fiftieth of the work of the full picture. See ViewerImpl::render_light().
//
class LightPicture
{
public:
    enum EList : uint32_t { Walls, Surfaces, Inside, ListsCount };
    //
    // What to do with a line, for each value of the lower 16 bits of its PathVertices::Look
    //
    enum : uint8_t { HIDDEN, WALL, SURFACE, INSIDE, THIN };
    using Rules = std::array<uint8_t, 1 << 16>;
    using Colors = std::function<uint32_t(const PathVertex&)>;

    LightPicture() = default;
    ~LightPicture() { reset(); }
    LightPicture(const LightPicture&) = delete;
    LightPicture& operator = (const LightPicture&) = delete;

    //
    // Makes the ribbons of all lines and sends them to the gpu. colors gives the color of a vertex, of which only the members that
    // belong to columns are filled in, as bytes: red, green, blue, 255. It is called by several threads at a time.
    //
    // seen: from find_seen(), lines of the inside that are seen all the same.
    //
    // box: the space the print takes.
    //
    void make(const PathVertices& vertices, const Rules& rules, const std::vector<uint64_t>& seen, const AABox& box, float thin, size_t layers_count, uint32_t columns, const Colors& colors);
    //
    // One bit for each vertex: a line of the inside begins there which nothing covers from above or from below
    //
    static std::vector<uint64_t> find_seen(const PathVertices& vertices, const Rules& rules);
    void reset();
    bool empty() const { return m_ribbons == nullptr; }
    //
    // The lines of a list which begin at the vertices first <= id < last. The shader has to be in use.
    //
    void render(EList list, size_t first, size_t last) const;
    size_t corners_count() const;
    // without the list of what is inside, which is only drawn where the print is cut
    size_t outside_corners_count() const { return m_counts[Walls] + m_counts[Surfaces]; }
    size_t size_in_bytes_gpu() const { return corners_count() * CORNER_SIZE; }

    //
    // What a position in the buffer has to be multiplied with, and what to add then, to get it in mm
    //
    float get_step() const { return m_step; }
    const Vec3& get_low() const { return m_low; }

    // the places in a buffer of their own: many chips look at nothing else until they know what of it is in the picture
    static constexpr const size_t PLACE_SIZE = 16;
    static constexpr const size_t CORNER_SIZE = PLACE_SIZE + sizeof(uint32_t);
    static constexpr const float TOLERANCE_MM = 0.04f;

private:
    std::shared_ptr<toolpaths_ribbons> m_ribbons;
    std::array<unsigned int, ListsCount> m_vao_ids{ 0, 0, 0 };
    std::array<unsigned int, ListsCount> m_places_ids{ 0, 0, 0 };
    std::array<unsigned int, ListsCount> m_colors_ids{ 0, 0, 0 };
    float m_step{ 1.0f };
    Vec3 m_low{ 0.0f, 0.0f, 0.0f };
    std::array<size_t, ListsCount> m_counts{ 0, 0, 0 };
};

} // namespace libvgcode

#endif // ENABLE_OPENGL_ES

#endif // VGCODE_LIGHTPICTURE_HPP
