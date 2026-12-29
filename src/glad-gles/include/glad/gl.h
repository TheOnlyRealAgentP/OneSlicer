// Android build: OpenGL ES 3.2 loader exposed under the names the desktop code uses.
// (glad2 "gles2" generated with --api gles2=3.2, see glad-gles/README)
#pragma once
#include <glad/gles2.h>

#define gladLoadGL        gladLoadGLES2
#define gladLoaderLoadGL  gladLoaderLoadGLES2

// Desktop extension flags the shared code still tests; GLES 3 has framebuffer objects in core.
#define GLAD_GL_ARB_framebuffer_object 1
#define GLAD_GL_EXT_framebuffer_object 0
#define GLAD_GL_ARB_compatibility      0

// ---- desktop names still used by the shared renderer, mapped onto their ES 3 core equivalents ----
// EXT_framebuffer_object / EXT_framebuffer_multisample
#define GL_FRAMEBUFFER_EXT              GL_FRAMEBUFFER
#define GL_RENDERBUFFER_EXT             GL_RENDERBUFFER
#define GL_COLOR_ATTACHMENT0_EXT        GL_COLOR_ATTACHMENT0
#define GL_DEPTH_ATTACHMENT_EXT         GL_DEPTH_ATTACHMENT
#define GL_STENCIL_ATTACHMENT_EXT       GL_STENCIL_ATTACHMENT
#define GL_FRAMEBUFFER_COMPLETE_EXT     GL_FRAMEBUFFER_COMPLETE
#define GL_MAX_SAMPLES_EXT              GL_MAX_SAMPLES
#define glGenFramebuffersEXT            glGenFramebuffers
#define glBindFramebufferEXT            glBindFramebuffer
#define glDeleteFramebuffersEXT         glDeleteFramebuffers
#define glFramebufferTexture2DEXT       glFramebufferTexture2D
#define glCheckFramebufferStatusEXT     glCheckFramebufferStatus
#define glGenRenderbuffersEXT           glGenRenderbuffers
#define glBindRenderbufferEXT           glBindRenderbuffer
#define glDeleteRenderbuffersEXT        glDeleteRenderbuffers
#define glRenderbufferStorageEXT        glRenderbufferStorage
#define glRenderbufferStorageMultisampleEXT glRenderbufferStorageMultisample
#define glFramebufferRenderbufferEXT    glFramebufferRenderbuffer
#define glBlitFramebufferEXT            glBlitFramebuffer
// double-precision depth clear value
#define glClearDepth(d)                 glClearDepthf(static_cast<GLfloat>(d))
// no polygon offset for lines in ES: use the fill one
#define GL_POLYGON_OFFSET_LINE          GL_POLYGON_OFFSET_FILL
// Multisample *textures* (sampler2DMS) are a desktop-only path here: the ES shaders do not declare
// msaa_samples, so the renderer never takes it. Keep the code compiling.
#define GL_MAX_DEPTH_TEXTURE_SAMPLES    0x910F
// GPU timer queries (FrameProfiler) are desktop-only: the null function pointer makes it inert.
#define GL_TIMESTAMP                    0x8E28
#define GL_READ_FRAMEBUFFER_EXT         GL_READ_FRAMEBUFFER
#define GL_DRAW_FRAMEBUFFER_EXT         GL_DRAW_FRAMEBUFFER
#define GL_MULTISAMPLE                  0x809D   // not an ES capability: call sites are guarded with SLIC3R_OPENGL_ES

// Desktop entry points the shared code names; ES has no equivalent, so they are inert (C++ only header).
static inline void glTexImage2DMultisample(GLenum, GLsizei, GLenum, GLsizei, GLsizei, GLboolean) {}
static inline void glQueryCounter(GLuint, GLenum) {}
static inline void glGetQueryObjectiv(GLuint, GLenum, GLint *p) { *p = 0; }
static inline void glGetQueryObjectui64v(GLuint, GLenum, GLuint64 *p) { *p = 0; }
// glDrawBuffer(mode) -> glDrawBuffers(1, &mode)
static inline void glDrawBuffer(GLenum mode) { glDrawBuffers(1, &mode); }
