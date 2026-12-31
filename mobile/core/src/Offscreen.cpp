#include "Offscreen.hpp"

#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <algorithm>
#include <cstdio>
#include <cstring>

#include "Platform.hpp"
#include "Viewport.hpp"

namespace orca {

Offscreen &Offscreen::get()
{
    static Offscreen o;
    return o;
}

static std::string failed(const char *what)
{
    char text[96];
    std::snprintf(text, sizeof text, "OpenGL ES: %s failed (0x%x)", what, unsigned(eglGetError()));
    return text;
}

std::string Offscreen::open(int width, int height)
{
    close();
    EGLDisplay d = platform::offscreen_display();
    if (d == EGL_NO_DISPLAY || !eglInitialize(d, nullptr, nullptr)) return "OpenGL ES 3 does not work here";
    eglBindAPI(EGL_OPENGL_ES_API);
    // the picture is drawn into a framebuffer of our own; the surface only has to be there
    const EGLint attrs[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR, EGL_RED_SIZE, 8,
                            EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_NONE};
    EGLConfig config;
    EGLint    n = 0;
    if (!eglChooseConfig(d, attrs, &config, 1, &n) || n < 1) return failed("choosing a format");
    const EGLint one_pixel[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE}, version[] = {EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE};
    m_surface = eglCreatePbufferSurface(d, config, one_pixel);
    if (m_surface == EGL_NO_SURFACE) return failed("making a surface");
    m_context = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
    if (m_context == EGL_NO_CONTEXT || !eglMakeCurrent(d, m_surface, m_surface, m_context)) {
        const std::string reason = failed("making a context");
        close();
        return reason;
    }
    const char *name = reinterpret_cast<const char *>(glGetString(GL_RENDERER));
    m_renderer = name ? name : "";
    Viewport::get().gl_created();
    if (!resize(width, height)) {
        close();
        return "OpenGL ES: no framebuffer of " + std::to_string(width) + " x " + std::to_string(height);
    }
    return {};
}

void Offscreen::free_framebuffers()
{
    glDeleteFramebuffers(1, &m_fbo);
    glDeleteFramebuffers(1, &m_out_fbo);
    glDeleteRenderbuffers(1, &m_color);
    glDeleteRenderbuffers(1, &m_depth);
    glDeleteRenderbuffers(1, &m_out_color);
    glDeleteBuffers(2, m_pbo);
    m_fbo = m_out_fbo = m_color = m_depth = m_out_color = m_pbo[0] = m_pbo[1] = 0;
    m_pbo_used[0] = m_pbo_used[1] = false;
    m_pbo_next = 0;
}

bool Offscreen::resize(int width, int height)
{
    if (!m_context) return false;
    GLint largest = 0;
    glGetIntegerv(GL_MAX_RENDERBUFFER_SIZE, &largest);
    if (width < 1 || height < 1 || width > largest || height > largest) return false;
    if (m_fbo && width == m_width && height == m_height) return true;
    free_framebuffers();
    auto buffer = [&](GLuint &name, GLenum format, GLenum attachment) {
        glGenRenderbuffers(1, &name);
        glBindRenderbuffer(GL_RENDERBUFFER, name);
        glRenderbufferStorage(GL_RENDERBUFFER, format, width, height);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, attachment, GL_RENDERBUFFER, name);
    };
    glGenFramebuffers(1, &m_out_fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, m_out_fbo);
    buffer(m_out_color, GL_RGB8, GL_COLOR_ATTACHMENT0);   // no transparency: a window has none either
    bool ok = glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    glGenFramebuffers(1, &m_fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, m_fbo);
    buffer(m_color, GL_RGBA8, GL_COLOR_ATTACHMENT0);
    buffer(m_depth, GL_DEPTH24_STENCIL8, GL_DEPTH_STENCIL_ATTACHMENT);
    ok = ok && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    glBindRenderbuffer(GL_RENDERBUFFER, 0);
    if (!ok) {
        free_framebuffers();
        return false;
    }
    m_width  = width;
    m_height = height;
    Viewport::get().resize(width, height);
    return true;
}

// the finished frame, upside down, where it is read from
bool Offscreen::flip()
{
    if (!m_context || !m_fbo) return false;
    const GLboolean scissor = glIsEnabled(GL_SCISSOR_TEST);
    glDisable(GL_SCISSOR_TEST);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, m_fbo);
    glBindFramebuffer(GL_DRAW_FRAMEBUFFER, m_out_fbo);
    glBlitFramebuffer(0, 0, m_width, m_height, 0, m_height, m_width, 0, GL_COLOR_BUFFER_BIT, GL_NEAREST);
    glBindFramebuffer(GL_FRAMEBUFFER, m_fbo);
    if (scissor) glEnable(GL_SCISSOR_TEST);
    return true;
}

bool Offscreen::draw()
{
    if (!m_context || !m_fbo) return false;
    glBindFramebuffer(GL_FRAMEBUFFER, m_fbo);
    const bool again = Viewport::get().draw();
    flip();
    glFlush();
    return again;
}

bool Offscreen::read(void *rgba, size_t size)
{
    if (!m_context || !m_fbo || size < size_t(m_width) * size_t(m_height) * 4) return false;
    glBindFramebuffer(GL_READ_FRAMEBUFFER, m_out_fbo);
    glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
    glPixelStorei(GL_PACK_ALIGNMENT, 4);
    glReadPixels(0, 0, m_width, m_height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, m_fbo);
    return glGetError() == GL_NO_ERROR;
}

bool Offscreen::read_previous(void *rgba, size_t size)
{
    const size_t bytes = size_t(m_width) * size_t(m_height) * 4;
    if (!m_context || !m_fbo || size < bytes) return false;
    if (!m_pbo[0]) {
        glGenBuffers(2, m_pbo);
        for (GLuint b : m_pbo) {
            glBindBuffer(GL_PIXEL_PACK_BUFFER, b);
            glBufferData(GL_PIXEL_PACK_BUFFER, GLsizeiptr(bytes), nullptr, GL_STREAM_READ);
        }
    }
    glBindFramebuffer(GL_READ_FRAMEBUFFER, m_out_fbo);
    glPixelStorei(GL_PACK_ALIGNMENT, 4);
    glBindBuffer(GL_PIXEL_PACK_BUFFER, m_pbo[m_pbo_next]);
    glReadPixels(0, 0, m_width, m_height, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
    m_pbo_used[m_pbo_next] = true;
    m_pbo_next ^= 1;
    bool ok = m_pbo_used[m_pbo_next];
    if (ok) {
        glBindBuffer(GL_PIXEL_PACK_BUFFER, m_pbo[m_pbo_next]);
        const void *p = glMapBufferRange(GL_PIXEL_PACK_BUFFER, 0, GLsizeiptr(bytes), GL_MAP_READ_BIT);
        if ((ok = p != nullptr)) {
            std::memcpy(rgba, p, bytes);
            glUnmapBuffer(GL_PIXEL_PACK_BUFFER);
        }
    }
    glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, m_fbo);
    return ok;
}

void Offscreen::close()
{
    EGLDisplay d = m_surface || m_context ? platform::offscreen_display() : EGL_NO_DISPLAY;
    if (d == EGL_NO_DISPLAY) return;
    if (m_context && eglGetCurrentContext() == m_context) free_framebuffers();
    eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    if (m_context) eglDestroyContext(d, m_context);
    if (m_surface) eglDestroySurface(d, m_surface);
    m_context = m_surface = nullptr;
    m_width = m_height = 0;
    m_renderer.clear();
}

} // namespace orca
