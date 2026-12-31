///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
// ORCA: the members of ViewerImpl for the light picture, included in the class (ViewerImpl.hpp) and defined in ViewerImplLight.cpp.
// They are apart so that the original can be joined without a conflict for every line.
public:
    void set_light_picture(bool light) { m_light_wanted = light; }
    bool has_light_picture() const;
    size_t count_seen_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix);
#ifdef ENABLE_OPENGL_ES
    size_t get_light_corners_count() const { return m_light.outside_corners_count(); }
#else
    size_t get_light_corners_count() const { return 0; }
#endif // ENABLE_OPENGL_ES

private:
    void init_light();
    void shutdown_light();
    void reset_light();
    void make_block_boxes();
    AABox get_blocks_box() const;
    // draws the segments: as the light picture when it is wanted, otherwise those that may be in the picture
    void render_light_or_segments(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position);
    // where seams and the other points are drawn: with the light picture a little nearer, because its ribbons would cover half of them
    Mat4x4 options_view(const Mat4x4& view_matrix) const;
    // the parts of the list of shown segments, among those which begin at the vertices first <= id < last, that may be in the picture
    std::vector<std::pair<size_t, size_t>> find_seen_segments(const ShownVertices& shown, const Mat4x4& view_matrix, const Mat4x4& projection_matrix, size_t first, size_t last) const;
    // calls draw for a part, or for the pieces of it that may be in the picture
    template<class F> void for_each_seen_piece(const ShownPart& part, bool reverse_order, F&& draw) const {
        if (m_seen_segments.empty()) {
            draw(part);
            return;
        }
        for (size_t n = 0; n < m_seen_segments.size(); ++n) {
            const auto& [first, last] = m_seen_segments[reverse_order ? m_seen_segments.size() - 1 - n : n];
            ShownPart piece = part;
            piece.set_visible(first, last);
            if (piece.visible_count > 0)
                draw(piece);
        }
    }

    bool m_light_wanted{ false };
    // the colors or what is shown changed: the light picture is made again when it is needed
    bool m_light_outdated{ true };
    // the vertices between which the shown lines begin, see update_enabled_entities()
    Interval m_drawn_range{ 0, 0 };
    // the space each block of PathVertices::BLOCK vertices takes, with the ends of its segments
    std::vector<AABox> m_block_boxes;
    // what render_segments() draws; nothing: all of it
    std::vector<std::pair<size_t, size_t>> m_seen_segments;

#ifdef ENABLE_OPENGL_ES
    void update_light();
    void render_light(const Mat4x4& view_matrix, const Mat4x4& projection_matrix, const Vec3& camera_position);
    bool is_outside_enough() const;
    void set_outside(const std::vector<uint64_t>& seen, const LightPicture::Rules& rules);
    const ShownPart& segments_part(size_t id) const { return m_draws_outside ? m_outside_parts[id] : m_texture_data.get_shown_part(ShownVertices::EKind::Segment, id); }

    SegmentBatch m_segment_batch;
    int m_uni_segments_first_segment_id{ -1 };
    LightPicture m_light;
    // all kinds of lines are shown, so the inside cannot be seen
    bool m_light_closed{ true };
    // The shown segments without those inside that cannot be seen as long as the print is not cut open. Made together with the light
    // picture, for the devices which need it: that leaves a third to a half of the segments for the full picture.
    ShownVertices m_outside;
    std::vector<ShownPart> m_outside_parts;
    bool m_draws_outside{ false };

    unsigned int m_light_shader_id{ 0 };
    struct LightUniforms
    {
        int low_and_step{ -1 };
        int reach{ -1 };
        int stacked{ -1 };
        int view_matrix{ -1 };
        int view_projection_matrix{ -1 };
        int camera_position{ -1 };
        int light_top_dir{ -1 };
        int exposure{ -1 };
        int saturation{ -1 };
        LayerColorsUniforms layer_colors;
    };
    LightUniforms m_uni_light;
#endif // ENABLE_OPENGL_ES
