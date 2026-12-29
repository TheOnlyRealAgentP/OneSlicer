#version 300 es
precision highp float;
precision highp int;

uniform mat4 view_model_matrix;
uniform mat4 projection_matrix;
uniform float offset;

in vec3 v_position;

out vec3 bary;

void main()
{
    int corner = gl_VertexID % 3;
    bary = vec3(corner == 0 ? 1.0 : 0.0, corner == 1 ? 1.0 : 0.0, corner == 2 ? 1.0 : 0.0);
    gl_Position = projection_matrix * view_model_matrix * vec4(v_position, 1.0);
    gl_Position.z -= offset * gl_Position.w;
}
