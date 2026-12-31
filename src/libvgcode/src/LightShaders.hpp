///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_LIGHTSHADERS_HPP
#define VGCODE_LIGHTSHADERS_HPP

namespace libvgcode {

// ORCA: the light picture, see LightPicture and ViewerImpl::render_light() in ViewerImplLight.cpp. A line is a ribbon that
// shows it as wide as it is seen from the camera.
static const char* Light_Vertex_Shader_ES =
"#version 300 es\n"
// toolpaths_corner: the place in steps from the lowest one and the layer; across the line, and half its width and height
"layout(location = 0) in highp vec4 place_and_layer;\n"
"layout(location = 1) in highp vec4 across_and_half;\n"
"layout(location = 2) in lowp vec4 vertex_color;\n"
"uniform highp vec4 low_and_step;\n"
"uniform highp float reach;\n"
// lines on top of each other, or side by side?
"uniform bool stacked;\n"
"uniform highp mat4 view_matrix;\n"
"uniform highp mat4 view_projection_matrix;\n"
"uniform highp vec3 camera_position;\n"
"uniform highp vec3 light_top_dir;\n"
"uniform highp float exposure;\n"
"uniform highp float saturation;\n"
// the same as in Segments_Vertex_Shader_ES
"const float light_top_diffuse = 0.6 * 0.8;\n"
"const vec3  light_front_dir = vec3(0.6985074, 0.1397015, 0.6985074);\n"
"const float light_front_diffuse = 0.6 * 0.3;\n"
"const float ambient = 0.3;\n"
"const float emission = 0.15;\n"
"const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);\n"
"uniform highp ivec2 lit_layers;\n"
"uniform highp int grey_below_layer;\n"
"uniform highp float dim_brightness;\n"
"out lowp vec3 color;\n"
"float lighting(vec3 eye_normal) {\n"
"  return light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0) + light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);\n"
"}\n"
"void main() {\n"
"  vec3 position = low_and_step.xyz + low_and_step.w * place_and_layer.xyz;\n"
"  int layer = int(place_and_layer.w);\n"
"  float corner = across_and_half.w < 0.0 ? -1.0 : 1.0;\n"
"  vec2 across = across_and_half.xy;\n"
"  vec2 right = normalize(across);\n"
"  vec2 size = abs(across_and_half.zw) / 4096.0;\n"
"  vec3 to_camera = camera_position - position;\n"
"  float beside = dot(to_camera.xy, right);\n"
"  float side = beside < 0.0 ? -1.0 : 1.0;\n"
"  float up = to_camera.z < 0.0 ? -1.0 : 1.0;\n"
// A line is as wide as it is seen: level when one looks at it from above, upright when one looks from the side, and slanted when one looks
// along it. Straightened lines may leave a gap that is not in the print, so each one reaches a little farther to the side.
"  float side_seen = abs(beside) * size.y;\n"
"  float top_seen = abs(to_camera.z) * size.x;\n"
"  bool level = top_seen > side_seen;\n"
"  float end_on = dot(to_camera.xy, vec2(-right.y, right.x));\n"
"  end_on = max(2.0 * end_on * end_on / dot(to_camera, to_camera) - 1.0, 0.0);\n"
"  float aside = level ? size.x + reach : mix(reach, size.x, end_on);\n"
"  vec3 offset = vec3(side * aside / 8192.0 * across, -up * size.y * (level ? end_on : 1.0));\n"
"  gl_Position = view_projection_matrix * vec4(position + corner * offset, 1.0);\n"
"  vec3 side_normal = mat3(view_matrix) * vec3(side * right, 0.0);\n"
"  vec3 up_normal = up * view_matrix[2].xyz;\n"
"  float near = lighting(side_normal);\n"
"  float far = lighting(-side_normal);\n"
"  float over = lighting(up_normal);\n"
"  float under = lighting(-up_normal);\n"
// The full picture shows of a line from the side what is under it, its side and what is over it, one after the other, and from above its side, what is
// over it and its far side. Here the light goes evenly from one edge to the other, as close to that as it can be. Where lines lie on top of each
// other the next one covers the part that is farther away.
"  float share = min(side_seen, top_seen) / max(max(side_seen, top_seen), 1e-6);\n"
"  float middle = level ? 0.5 * over + 0.25 * (near + far) + 0.25 * share * (near - far) : 0.5 * near + 0.25 * (over + under) + 0.25 * share * (over - under);\n"
"  float light = middle - corner * mix(level ? 0.25 * (over - near) : 0.375 * (over - under), 0.5 * (over - near), share);\n"
"  if (level && stacked)\n"
"    light = mix(light, corner > 0.0 ? near : near + (over - near) * 2.0 / (1.0 + share), min(2.5 * share, 1.0));\n"
"  vec3 rgb = vertex_color.rgb;\n"
"  if (layer != lit_layers.x && layer != lit_layers.y) {\n"
"    if (dim_brightness >= 0.0)\n"
"      rgb *= dim_brightness;\n"
"    else if (layer < grey_below_layer)\n"
"      rgb = vec3(64.0 / 255.0);\n"
"  }\n"
"  rgb *= (ambient + emission + light) * exposure;\n"
"  color = clamp(mix(vec3(dot(rgb, LUMA)), rgb, saturation), 0.0, 1.0);\n"
"}\n";

static const char* Light_Fragment_Shader_ES =
"#version 300 es\n"
"precision mediump float;\n"
"in lowp vec3 color;\n"
"out vec4 fragment_color;\n"
"void main() {\n"
"  fragment_color = vec4(color, 1.0);\n"
"}\n";

} // namespace libvgcode

#endif // VGCODE_LIGHTSHADERS_HPP
