uniform sampler2D nodes,trees,carNodes;
uniform mat4 invCar,carPose,trafficMatrix[8];
uniform vec3 trafficPaint[8],trafficShape[8],trafficCabin[8];
uniform float movingCount;
uniform vec3 paint;
uniform float brake,tracing,wet;
vec4 dataAt(sampler2D hierarchy,int addr){return texelFetch(hierarchy,ivec2(addr&2047,addr>>11),0);}
// Intersect a moving car proxy using its own local coordinate frame. This
// keeps its reflected silhouette and brake lights attached to the chassis.
float boxHit(vec3 origin,vec3 inverseDir,vec3 center,vec3 halfSize){
    vec3 a=(center-origin)*inverseDir;
    vec3 b=halfSize*abs(inverseDir);
    vec3 t0=a-b,t1=a+b;
    float nearT=max(t0.x,max(t0.y,t0.z));
    float farT=min(t1.x,min(t1.y,t1.z));
    return nearT>0. && nearT<farT?nearT:1e5;
}
void vehicleRay(mat4 local,vec3 bodyColor,vec3 shape,vec3 cab,float braking,vec3 ro,vec3 rd,inout float best,inout vec3 radiance,inout float hitKind){
    vec3 o=(local*vec4(ro,1.)).xyz,d=mat3(local)*rd;
    vec3 idir=1./(d+vec3(.0000001));
    float body=boxHit(o,idir,vec3(0.,.51,0.),vec3(shape.x,.348,shape.z));
    float ch=max(.02,(shape.y-.80)*.5);
    float cabin=boxHit(o,idir,vec3(0.,.80+ch,cab.x),vec3(cab.z,ch,cab.y));
    float wheel=boxHit(vec3(abs(o.x),o.y,o.z),vec3(sign(o.x),1.,1.)*idir,vec3(.874,.32,1.39),vec3(.146,.32,.297));
    float t=min(wheel,min(cabin,body));
    if(t>=best)return;
    vec3 h=o+d*t;
    best=t;
    hitKind=-1.;
    radiance=(t==body?bodyColor*.62:vec3(.08,.096,.11))*(1.-night*.7);
    if(h.y<.28)radiance=vec3(.038);
    if(h.z>shape.z-.04&&abs(h.y-.71)<.048&&abs(h.x)<shape.x*.95)
        radiance=vec3(1.36,.044,.017)*(.86+braking*1.6);
    if(h.z< -shape.z+.04&&abs(h.y-.61)<.069&&abs(h.x)>.49)radiance=vec3(1.38,1.36,1.2);
}
// Follow a specular ray through a world-space BVH. Triangle data contains
// a vertex and two edges for two-sided Moller-Trumbore intersections.
void geometryRay(sampler2D hierarchy,vec3 ro,vec3 rd,float rough,bool model,inout float best,inout vec3 hit,inout vec3 hitN,inout float hitKind,inout bool hitModel){
    vec3 inverseDir=1./(rd+vec3(.0000001));
    int at=0,end=int(dataAt(hierarchy,0).w);
    for(int visit=0;visit<144;visit++){
        if(at>=end)break;
        vec4 lo=dataAt(hierarchy,at),hi=dataAt(hierarchy,at+1);
        vec3 u=(lo.xyz-ro)*inverseDir,v=(hi.xyz-ro)*inverseDir;
        vec3 nearV=min(u,v),farV=max(u,v);
        float start=max(.028,max(nearV.x,max(nearV.y,nearV.z)));
        float finish=min(best,min(farV.x,min(farV.y,farV.z)));
        if(finish<start){at=int(lo.w); continue;}
        at+=2;
        int count=int(hi.w);
        for(int i=0;i<count;i++){
            vec4 a=dataAt(hierarchy,at),e=dataAt(hierarchy,at+1),f=dataAt(hierarchy,at+2);
            at+=3;
            vec3 p=cross(rd,f.xyz);
            float det=dot(e.xyz,p);
            if(abs(det)<.000001)continue;
            vec3 s=ro-a.xyz;
            float b=dot(s,p)/det;
            if(b<0.||b>1.)continue;
            vec3 q=cross(s,e.xyz);
            float c=dot(rd,q)/det;
            if(c<0.||b+c>1.)continue;
            float t=dot(f.xyz,q)/det;
            if(t<.045||t>=best)continue;
            vec3 base=mod(floor(a.w/vec3(65536.,256.,1.)),256.)/255.;
            if(e.w==9.){
                vec2 coords=mod(f.w,2.)==0.?vec2(b+c,1.-c):vec2(b,1.-b-c);
                coords.x=(floor(f.w*.5)+coords.x)*.25;
                vec4 foliage=textureLod(trees,coords,clamp(rough+t*.048,1.,5.));
                if(foliage.a<.38)continue;
                base=foliage.rgb/max(foliage.a,.45);
            }
            vec3 normal=normalize(cross(e.xyz,f.xyz));
            if(dot(normal,rd)>0.)normal=-normal;
            float diff=max(0.,dot(normal,sun));
            hit=base*(vec3(.52,.6,.69)+vec3(.64,.54,.43)*diff)*(1.-night*.79);
            if(e.w==4.)hit=base*(model?1.27+brake:1.);
            if(e.w==26.)hit=base*(1.2+night*2.2);
            if(model){
                if(e.w==6.)hit=paint*(.41+.62*diff)*(1.-night*.77);
                if(e.w==5.)hit=vec3(.065,.103,.134)*(1.-night*.68);
                if(e.w==10.)hit=base*.63;
            }
            best=t;
            hitN=normal;
            hitKind=e.w;
            hitModel=model;
        }
    }
}
// Early-out occlusion query over the same BVH, used for ray-traced sun shadows.
bool occludedBVH(sampler2D hierarchy,vec3 ro,vec3 rd,float maxT){
    vec3 inverseDir=1./(rd+vec3(.0000001));
    int at=0,end=int(dataAt(hierarchy,0).w);
    for(int visit=0;visit<144;visit++){
        if(at>=end)break;
        vec4 lo=dataAt(hierarchy,at),hi=dataAt(hierarchy,at+1);
        vec3 u=(lo.xyz-ro)*inverseDir,v=(hi.xyz-ro)*inverseDir;
        vec3 nearV=min(u,v),farV=max(u,v);
        float start=max(.028,max(nearV.x,max(nearV.y,nearV.z)));
        float finish=min(maxT,min(farV.x,min(farV.y,farV.z)));
        if(finish<start){at=int(lo.w); continue;}
        at+=2;
        int count=int(hi.w);
        for(int i=0;i<count;i++){
            vec4 a=dataAt(hierarchy,at),e=dataAt(hierarchy,at+1),f=dataAt(hierarchy,at+2);
            at+=3;
            vec3 p=cross(rd,f.xyz);
            float det=dot(e.xyz,p);
            if(abs(det)<.000001)continue;
            vec3 s=ro-a.xyz;
            float b=dot(s,p)/det;
            if(b<0.||b>1.)continue;
            vec3 q=cross(s,e.xyz);
            float c=dot(rd,q)/det;
            if(c<0.||b+c>1.)continue;
            float t=dot(f.xyz,q)/det;
            if(t<.045||t>=maxT)continue;
            if(e.w==9.){
                vec2 coords=mod(f.w,2.)==0.?vec2(b+c,1.-c):vec2(b,1.-b-c);
                coords.x=(floor(f.w*.5)+coords.x)*.25;
                if(textureLod(trees,coords,1.2).a<.38)continue;
            }
            return true;
        }
    }
    return false;
}
bool trafficOccluded(vec3 ro,vec3 rd,float maxT){
    for(int k=0;k<int(movingCount);k++){
        vec3 o=(trafficMatrix[k]*vec4(ro,1.)).xyz,d=mat3(trafficMatrix[k])*rd;
        vec3 idir=1./(d+vec3(.0000001));
        vec3 shape=trafficShape[k],cab=trafficCabin[k];
        float ch=max(.02,(shape.y-.80)*.5);
        float body=boxHit(o,idir,vec3(0.,.51,0.),vec3(shape.x,.348,shape.z));
        float cabin=boxHit(o,idir,vec3(0.,.80+ch,cab.x),vec3(cab.z,ch,cab.y));
        if(min(body,cabin)<maxT)return true;
    }
    return false;
}
// Soft ray-traced visibility for the moving cars only: two jittered samples
// over a slightly enlarged sun disc against the small car BVH and the traffic
// proxies. World casters stay on the shadow map (combined multiplicatively
// by the caller), which keeps this to near-car pixels instead of a second
// fullscreen world traversal.
float traceShadow(vec3 pos,vec3 n){
    if(tracing<.5)return 1.;
    vec3 ro=pos+n*.035;
    vec3 t=normalize(cross(sun,abs(sun.y)>.9?vec3(1.,0.,0.):vec3(0.,1.,0.)));
    vec3 b=cross(sun,t);
    float vis=0.;
    for(int i=0;i<2;i++){
        vec2 px=gl_FragCoord.xy+vec2(float(i)*17.17,float(i)*29.31);
        float ang=hash(px)*6.2831853;
        float rad=.028*sqrt(hash(px*1.37+7.7));
        vec3 dir=normalize(sun+(t*cos(ang)+b*sin(ang))*rad);
        float maxT=95.;
        vec3 lo=(invCar*vec4(ro,1.)).xyz,ld=mat3(invCar)*dir;
        float gate=boxHit(lo,1./(ld+vec3(1e-7)),vec3(0.,.96,0.),vec3(1.35,1.04,3.));
        bool occ=false;
        if(gate<maxT||(abs(lo.x)<1.35&&abs(lo.z)<3.))
            occ=occludedBVH(carNodes,lo,ld,maxT);
        if(!occ)occ=trafficOccluded(ro,dir,maxT);
        vis+=occ?0.:1.;
    }
    return vis*.5;
}
// Single non-recursive core trace (GLSL 150 here forbids recursion). The
// wrapper below adds at most one extra specular bounce on top of it.
vec3 traceCore(vec3 ro,vec3 rd,float rough,bool road,float maxDist,inout float hitDist,inout vec3 hitN,inout float hitKind,inout bool hitModel){
    vec3 env=environment(rd,rough);
    if(rd.y<0.) env=mix(env,vec3(.19,.193,.18)*(1.-.75*night),smoothstep(.0,.18,-rd.y));
    hitDist=1e5;
    hitN=vec3(0.,1.,0.);
    hitKind=-1.;
    hitModel=false;
    if(tracing<.5)return env;
    vec3 hit=env;
    float best=maxDist;
    float reach=maxDist;
    if(road){
        vec3 localO=(invCar*vec4(ro,1.)).xyz;
        vec3 localD=mat3(invCar)*rd;
        float gate=boxHit(localO,1./(localD+vec3(1e-7)),vec3(0.,.96,0.),vec3(1.35,1.04,3.));
        if(gate<best || (abs(localO.x)<1.35 && abs(localO.z)<3.))
            geometryRay(carNodes,localO,localD,rough,true,best,hit,hitN,hitKind,hitModel);
    }
    for(int k=0;k<int(movingCount);k++)vehicleRay(trafficMatrix[k],trafficPaint[k],trafficShape[k],trafficCabin[k],0.,ro,rd,best,hit,hitKind);
    geometryRay(nodes,ro,rd,rough,false,best,hit,hitN,hitKind,hitModel);
    hitDist=best;
    return mix(hit,env,smoothstep(reach*.59,reach,best));
}
vec3 traceRayB(vec3 ro,vec3 rd,float rough,bool road,float maxDist,bool bounce,inout float hitDist){
    vec3 hitN;
    float hitKind;
    bool hitModel;
    vec3 hit=traceCore(ro,rd,rough,road,maxDist,hitDist,hitN,hitKind,hitModel);
    // One extra specular bounce off glossy hits (paint, glass, metal), so a
    // wet-road reflection of the car shows the sky/roof reflected in the car.
    if(bounce&&hitDist<maxDist*.59&&(hitKind==5.||hitKind==6.||hitKind==10.)){
        vec3 wn=hitModel?mat3(carPose)*hitN:hitN;
        float ndv=clamp(dot(-rd,wn),0.,1.);
        float w=(.18+.82*pow(1.-ndv,3.))*.5*(hitKind==6.?.65:1.);
        vec3 r2=reflect(rd,wn);
        float d2;
        vec3 hitN2;
        float hitKind2;
        bool hitModel2;
        vec3 b2=traceCore(ro+rd*hitDist+wn*.03,r2,rough+.6,true,56.,d2,hitN2,hitKind2,hitModel2);
        hit=mix(hit,b2,w);
    }
    return hit;
}
vec3 traceRay(vec3 ro,vec3 rd,float rough,bool road){
    float d;
    return traceRayB(ro,rd,rough,road,road?56.:96.,true,d);
}
// Note: a per-pixel diffuse GI hemisphere ray was tried here and removed —
// a miss ray costs a full 240k-triangle BVH walk per pixel, which dropped
// the game from ~120 fps to ~18 fps at 2560x1600 for a subtle gain. The
// traced terms that remain are the bounded ones: specular reflections
// (short `best` prunes the walk), one glossy second bounce, car shadows,
// and environment-map ambient.
