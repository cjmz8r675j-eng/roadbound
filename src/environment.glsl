uniform sampler2D panorama;
uniform vec3 sun,eye;
uniform float time,night,city,overcast,rain;
float hash(vec2 p){vec3 q=fract(p.xyx*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);}
vec3 environment(vec3 ray,float lod){
    float elevation=asin(clamp(ray.y,-1.,1.));
    vec2 st=vec2(atan(ray.x,-ray.z)*.15915494+.802,.499-elevation*.308);
    if(city>.5) st.y=.34-.201*max(elevation,0.);
    vec3 c=textureLod(panorama,st,lod).rgb;
    float haze=exp(-abs(elevation)*4.1);
    c=mix(c*vec3(1.08,1.036,1.03),vec3(.68,.765,.80),.23*haze);
    float align=max(0.,dot(ray,sun));
    float golden=(1.-smoothstep(.08,.46,sun.y))*(1.-smoothstep(.60,.98,night));
    float horizon=exp(-abs(elevation)*5.);
    c=mix(c,c*vec3(1.12,.76,.53)+vec3(.20,.055,.012)*horizon,
        golden*(.40+.25*max(0.,dot(normalize(vec3(ray.x,0.,ray.z)),normalize(vec3(sun.x,0.,sun.z)))))*(1.-overcast*.8));
    c=mix(c,vec3(.59,.63,.67)*(1.+max(ray.y,0.)*.16),overcast*.80*smoothstep(-.14,.17,ray.y));
    c+=mix(vec3(.99,.79,.55),vec3(1.9,.61,.16),golden)
        *(.29*pow(align,13.)+1.4*pow(align,520.))*(1.-overcast*.9);
    return mix(c,c*vec3(.087,.142,.246)+vec3(.014,.024,.064)*haze,night);
}
vec3 grade(vec3 c,vec2 screen){
    c=max(c,vec3(0.))*mix(.95,1.05,night);
    // ACES filmic tonemapping (Narkowicz fit): rolls off sun/sky highlights
    // instead of clipping and keeps saturated albedos (grass, paint) from
    // blowing out the way the old display-space shoulder did.
    c=clamp((c*(2.51*c+.03))/(c*(2.43*c+.59)+.14),0.,1.);
    float luma=dot(c,vec3(.2126,.7152,.0722));
    c=mix(vec3(luma),c,1.18);
    float vignette=1.-.13*pow(dot(screen,screen)*.5,1.4);
    c*=vignette;
    // Subtle animated film grain; also dithers the tonemapped gradient.
    vec2 pix=(screen*.5+.5)*vec2(1920.,1200.)+floor(time*24.)*317.3;
    c+=(hash(pix)-.5)*.026*(1.-luma*.65);
    if(rain>.01){
        vec2 streak=vec2(screen.x+screen.y*.16,screen.y)*vec2(135.,17.);
        streak.y+=time*27.;
        vec2 id=floor(streak);
        float phase=hash(id+vec2(13.,3.));
        vec2 local=fract(streak);
        float line=(1.-smoothstep(.014,.082,abs(local.x-phase)))
            *smoothstep(.08,.48,local.y)*(1.-smoothstep(.51,.98,local.y));
        float density=step(1.-rain*.36,hash(id));
        c=mix(c,vec3(.72,.79,.86)*(1.-night*.66),line*density*(.17+.19*rain));
    }
    return clamp(c,0.,1.);
}
