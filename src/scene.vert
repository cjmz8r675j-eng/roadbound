#version 150 core
in vec3 position,normal,color;
in float kind;
in vec2 tex;
out vec2 uv;
uniform mat4 vp,lightVP;
out vec3 point,n,tint;
out float mat;
out vec4 shadow;
void main(){
    point=position; uv=tex; n=normal; tint=color; mat=kind;
    shadow=lightVP*vec4(position,1.);
    gl_Position=vp*vec4(position,1.);
}
