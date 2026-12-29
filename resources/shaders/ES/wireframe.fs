#version 300 es
precision highp float;
precision highp int;

uniform vec4 uniform_color;

in vec3 bary;

out vec4 out_color;

void main()
{
    vec3 d = fwidth(bary);
    vec3 a = smoothstep(vec3(0.0), d * 1.2, bary);
    float edge = 1.0 - min(min(a.x, a.y), a.z);
    if (edge < 0.05)
        discard;
    out_color = vec4(uniform_color.rgb, uniform_color.a * edge);
}
