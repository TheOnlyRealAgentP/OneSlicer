#version 300 es
precision highp float;
precision highp int;

uniform mat4 view_model_matrix;
uniform mat4 projection_matrix;

// v_position.w = coordinate along the line
in vec4 v_position;

out float coord_s;

void main()
{
    coord_s = v_position.w;
    gl_Position = projection_matrix * view_model_matrix * vec4(v_position.xyz, 1.0);
}
