///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_SEGMENTBATCH_HPP
#define VGCODE_SEGMENTBATCH_HPP

#include <cstddef>

namespace libvgcode {

//
// ORCA: draws the segments on OpenGL ES as one list of triangles instead of as instances (SegmentTemplate).
//
// An instance of eight vertices is so small that many graphics chips are kept busy by the instances alone, and a browser that draws
// with the processor handles each one as a drawing of its own. So the indices of a segment are written out for some thousand segments,
// and gl_VertexID says which segment a vertex belongs to.
//
class SegmentBatch
{
public:
    SegmentBatch() = default;
    ~SegmentBatch() { shutdown(); }
    SegmentBatch(const SegmentBatch&) = delete;
    SegmentBatch& operator = (const SegmentBatch&) = delete;

    void init();
    void shutdown();
    //
    // first_segment_id: the uniform which tells the shader where a part of the list begins
    //
    void render(size_t count, int first_segment_id) const;

private:
    unsigned int m_vao_id{ 0 };
    unsigned int m_ibo_id{ 0 };
};

} // namespace libvgcode

#endif // VGCODE_SEGMENTBATCH_HPP
