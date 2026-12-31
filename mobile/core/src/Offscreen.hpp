// The 3D view drawn into memory, without a window: an OpenGL ES 3 context, a framebuffer like the one Android's
// GLSurfaceView gives the core (RGBA8, 24 bits of depth, 8 of stencil), and its picture for the app to show or save.
// One thread owns it: open, resize, draw, read and close are called there.
#pragma once
#include <cstddef>
#include <string>

namespace orca {

class Offscreen
{
public:
    static Offscreen &get();

    // makes the context and the view's OpenGL objects. The reason when it fails, empty when ready
    std::string open(int width, int height);
    bool        is_open() const { return m_context != nullptr; }
    bool        resize(int width, int height);
    // one frame of the view (Viewport::draw); true: it is not finished, draw again
    bool        draw();
    // the frame drawn last: RGBA, the top row first, width * 4 bytes a row
    bool        read(void *rgba, size_t size);
    // the same without waiting for the graphics card: starts copying the frame drawn last and hands out the one started
    // before. false: nothing was started since open / resize
    bool        read_previous(void *rgba, size_t size);
    void        close();
    const std::string &renderer() const { return m_renderer; }

private:
    void        free_framebuffers();
    bool        flip();
    void       *m_context{nullptr};
    void       *m_surface{nullptr};
    unsigned    m_fbo{0}, m_color{0}, m_depth{0};      // what the view draws into
    unsigned    m_out_fbo{0}, m_out_color{0};          // the same upside down: OpenGL's first row is the bottom one
    unsigned    m_pbo[2]{0, 0};
    bool        m_pbo_used[2]{false, false};
    int         m_pbo_next{0};
    int         m_width{0}, m_height{0};
    std::string m_renderer;
};

} // namespace orca
