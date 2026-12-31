in vec2 uv;
out vec4 result;
uniform mat4 inv;
void main(){
    vec4 wp=inv*vec4(uv,0.,1.);
    vec3 ray=normalize(wp.xyz/wp.w-eye);
    vec3 sky=environment(ray,0.);
    sky+=night*(1.-overcast)*step(.99945,hash(floor(ray.xz/(.1+max(ray.y,0.))*730.)))*smoothstep(.25,.48,ray.y)*.6;
    result=vec4(grade(sky,uv),1.);
}
