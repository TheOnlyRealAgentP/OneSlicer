///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_PATHVERTICES_HPP
#define VGCODE_PATHVERTICES_HPP

#include "PathVertex.hpp"

#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <iterator>
#include <memory>
#include <utility>
#include <vector>

struct toolpaths_store;
struct toolpaths_marks;

namespace libvgcode {

struct PrintSummary;

//
// The vertices of a print, held by the compact store of src/toolpaths in about a third of the memory of a
// std::vector<PathVertex>. Vertices are added at the end, then finish() is called, and from there on they are read
// only. They are handed out by value. Copies share the same vertices.
//
// Two members of PathVertex are not kept: weight goes into the center of gravity as the vertex is added, and
// layer_duration follows from the layer times (see ViewerImpl::get_vertex_at()).
//
// Reading through operator[] or an iterator remembers the last block read, so one PathVertices must not be read by two
// threads at a time. Two copies may be.
//
class PathVertices
{
public:
    static constexpr const size_t BLOCK = 1024;
    //
    // Values kept for each vertex, 32 bits each
    //
    enum Column : uint32_t { X, Y, Z, Height, Width, Feedrate, ActualFeedrate, Mm3PerMm, FanSpeed, Temperature, Look, GCodeId,
        LayerId, Time0, Time1, PressureAdvance, Acceleration, Jerk, ColumnsCount };
    static constexpr const uint32_t ALL_COLUMNS = (1u << ColumnsCount) - 1;
    //
    // What Look packs: role, type, extruder id and color id, from the lowest byte up
    //
    static EGCodeExtrusionRole look_role(uint32_t look) { return static_cast<EGCodeExtrusionRole>(look & 0xff); }
    static EMoveType look_type(uint32_t look) { return static_cast<EMoveType>((look >> 8) & 0xff); }

    PathVertices() = default;
    PathVertices(const PathVertices& other) : m_store(other.m_store), m_summary(other.m_summary), m_size(other.m_size), m_cog(other.m_cog),
        m_finished(other.m_finished) { assert(other.m_finished || other.m_size == 0); }
    PathVertices(PathVertices&& other) noexcept { swap(other); }
    PathVertices& operator = (PathVertices other) noexcept { swap(other); return *this; }
    void swap(PathVertices& other) noexcept;

    void push_back(const PathVertex& v);
    void finish();

    size_t size() const { return m_size; }
    bool empty() const { return m_size == 0; }
    size_t size_in_bytes_cpu() const;

    PathVertex operator[](size_t id) const {
        if (m_cached_block != id / BLOCK || m_cache.empty())
            load_block(id / BLOCK);
        return m_cache[id % BLOCK];
    }
    //
    // Copies count values of one column, starting from vertex first
    //
    void read_column(Column column, size_t first, size_t count, uint32_t* out) const;
    //
    // Calls f(size_t id, const PathVertex& v) for the vertices first <= id < last, in order. Only the members which belong
    // to columns (one bit each, 1 << Column) are filled in, reading fewer is faster. May be used by several threads at a time.
    //
    template<class F> void for_each(size_t first, size_t last, uint32_t columns, F&& f) const {
        std::vector<PathVertex> block(std::min(last - std::min(first, last), BLOCK));
        while (first < last) {
            const size_t count = std::min(last - first, BLOCK - first % BLOCK);
            read(first, count, columns, block.data());
            for (size_t i = 0; i < count; ++i)
                f(first + i, static_cast<const PathVertex&>(block[i]));
            first += count;
        }
    }
    //
    // Mass and mass times position (x, y, z) of the material extruded for the object itself
    //
    struct CenterOfGravity { double mass{ 0.0 }; std::array<double, 3> moment{ 0.0, 0.0, 0.0 }; };
    const CenterOfGravity& center_of_gravity() const { return m_cog; }
    //
    // What follows from all vertices together, after finish(). Not to be called if there are none.
    //
    const PrintSummary& summary() const { return *m_summary; }

    //
    // Random access iterator which gives the vertices by value
    //
    class const_iterator
    {
    public:
        using iterator_category = std::random_access_iterator_tag;
        using value_type        = PathVertex;
        using difference_type   = std::ptrdiff_t;
        using reference         = PathVertex;
        struct pointer { PathVertex v; const PathVertex* operator->() const { return &v; } };

        const_iterator() = default;
        const_iterator(const PathVertices* vertices, size_t id) : m_vertices(vertices), m_id(id) {}

        PathVertex operator*() const { return (*m_vertices)[m_id]; }
        pointer operator->() const { return { (*m_vertices)[m_id] }; }
        PathVertex operator[](difference_type n) const { return (*m_vertices)[m_id + n]; }

        const_iterator& operator++() { ++m_id; return *this; }
        const_iterator& operator--() { --m_id; return *this; }
        const_iterator operator++(int) { const_iterator ret = *this; ++m_id; return ret; }
        const_iterator operator--(int) { const_iterator ret = *this; --m_id; return ret; }
        const_iterator& operator+=(difference_type n) { m_id += n; return *this; }
        const_iterator& operator-=(difference_type n) { m_id -= n; return *this; }
        friend const_iterator operator+(const_iterator it, difference_type n) { return it += n; }
        friend const_iterator operator+(difference_type n, const_iterator it) { return it += n; }
        friend const_iterator operator-(const_iterator it, difference_type n) { return it -= n; }
        friend difference_type operator-(const const_iterator& a, const const_iterator& b) { return static_cast<difference_type>(a.m_id) - static_cast<difference_type>(b.m_id); }
        friend bool operator==(const const_iterator& a, const const_iterator& b) { return a.m_id == b.m_id; }
        friend bool operator!=(const const_iterator& a, const const_iterator& b) { return a.m_id != b.m_id; }
        friend bool operator<(const const_iterator& a, const const_iterator& b) { return a.m_id < b.m_id; }
        friend bool operator>(const const_iterator& a, const const_iterator& b) { return a.m_id > b.m_id; }
        friend bool operator<=(const const_iterator& a, const const_iterator& b) { return a.m_id <= b.m_id; }
        friend bool operator>=(const const_iterator& a, const const_iterator& b) { return a.m_id >= b.m_id; }

    private:
        const PathVertices* m_vertices{ nullptr };
        size_t m_id{ 0 };
    };
    using const_reverse_iterator = std::reverse_iterator<const_iterator>;

    const_iterator begin() const { return { this, 0 }; }
    const_iterator end() const { return { this, m_size }; }
    const_reverse_iterator rbegin() const { return const_reverse_iterator(end()); }
    const_reverse_iterator rend() const { return const_reverse_iterator(begin()); }

private:
    using Row = std::array<uint32_t, ColumnsCount>;

    void read(size_t first, size_t count, uint32_t columns, PathVertex* out) const;
    void load_block(size_t block) const;
    void push_waiting();

    friend class ShownVertices;
    friend class LightPicture;

    std::shared_ptr<toolpaths_store> m_store;
    std::shared_ptr<PrintSummary> m_summary;
    size_t m_size{ 0 };
    CenterOfGravity m_cog;
    bool m_finished{ false };
    std::vector<Row> m_waiting;
    std::array<float, 3> m_last_position{ 0.0f, 0.0f, 0.0f };

    mutable std::vector<PathVertex> m_cache;
    mutable size_t m_cached_block{ 0 };
};

//
// The vertices to be drawn as segments and as option markers, over the whole print. A part of the print is then a part of
// each list: from count_before(kind, first vertex) to count_before(kind, last vertex).
//
class ShownVertices
{
public:
    enum class EKind : uint32_t { Segment, Option };
    //
    // What to do with a vertex, for each value of the lower 16 bits of its PathVertices::Look: its type and role
    //
    enum : uint8_t { HIDDEN, SEGMENT, OPTION };
    using Rules = std::array<uint8_t, 1 << 16>;

    ShownVertices() = default;
    //
    // A segment is shown only if the bit of its first vertex is set in valid_lines
    //
    ShownVertices(const PathVertices& vertices, const Rules& rules, const std::vector<unsigned long long>& valid_lines);

    bool empty() const { return m_marks == nullptr; }
    //
    // The ids of the vertices, in order, until drop_ids()
    //
    std::pair<const uint32_t*, size_t> ids(EKind kind) const;
    void drop_ids();
    size_t count_before(EKind kind, size_t id) const;

private:
    std::shared_ptr<toolpaths_store> m_store;
    std::shared_ptr<toolpaths_marks> m_marks;
};

} // namespace libvgcode

#endif // VGCODE_PATHVERTICES_HPP
